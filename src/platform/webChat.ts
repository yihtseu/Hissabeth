/**
 * The PWA assistant's agent loop over the hosted gateway
 * (docs/assistant-protocol.md). The gateway answers one model round per
 * request and keeps nothing; the conversation the model sees lives here, in
 * each conversation's `transcript`, and every tool runs in the WASM backend.
 */
import { i18n } from '../i18n';
import { kvGet, kvSet } from './storage';
import { wasmCallTool, wasmToolsSchema } from './wasmClient';
import { AssistantError, assistantFetch, updateAssistantBalance } from './assistant';
import type { ChatAttachment, ChatEntry, Conversation } from '../stores/chat';

const WEB_CHAT_HISTORY_KEY = 'web_chat_history';
/** Rounds the client runs after one user message before it stops asking. */
const MAX_ROUNDS = 16;
const TOOL_RESULT_CHARS = 24000;

export async function loadWebChatHistory(): Promise<Conversation[]> {
    return (await kvGet<Conversation[]>(WEB_CHAT_HISTORY_KEY)) ?? [];
}

export async function saveWebChatHistory(conversations: Conversation[]): Promise<void> {
    await kvSet(WEB_CHAT_HISTORY_KEY, conversations.slice(0, 50));
}

export type AssistantPart =
    | { type: 'text'; text: string }
    | { type: 'image'; mime: string; data: string };

export interface AssistantToolCall {
    id: string;
    name: string;
    arguments: Record<string, unknown>;
}

export type AssistantMessage =
    | { role: 'user'; content: AssistantPart[] }
    | { role: 'assistant'; content: AssistantPart[]; tool_calls?: AssistantToolCall[] }
    | { role: 'tool'; tool_call_id: string; content: string; is_error?: boolean }
    | { role: 'summary'; content: string };

interface AssistantTool {
    name: string;
    description: string;
    input_schema: Record<string, unknown>;
}

interface RawToolSpec {
    name: string;
    description?: string;
    inputSchema?: Record<string, unknown>;
    parameters?: Record<string, unknown>;
}

let cachedTools: AssistantTool[] | null = null;

async function localTools(): Promise<AssistantTool[]> {
    if (cachedTools) return cachedTools;
    const raw = (await wasmToolsSchema()) as RawToolSpec[] | { tools?: RawToolSpec[] };
    const list = Array.isArray(raw) ? raw : (raw.tools ?? []);
    cachedTools = list.map((spec) => ({
        name: spec.name,
        description: spec.description ?? '',
        input_schema: spec.inputSchema ?? spec.parameters ?? { type: 'object', properties: {} },
    }));
    return cachedTools;
}

/** The text-only transcript of a conversation saved before transcripts were kept. */
export function transcriptFromEntries(entries: ChatEntry[]): AssistantMessage[] {
    const messages: AssistantMessage[] = [];
    for (const entry of entries) {
        if (entry.kind === 'user' && entry.text)
            messages.push({ role: 'user', content: [{ type: 'text', text: entry.text }] });
        else if (entry.kind === 'text' && entry.text)
            messages.push({ role: 'assistant', content: [{ type: 'text', text: entry.text }] });
    }
    return messages;
}

export function userMessage(prompt: string, images: ChatAttachment[]): AssistantMessage {
    return {
        role: 'user',
        content: [
            ...(prompt ? [{ type: 'text' as const, text: prompt }] : []),
            ...images.map((image) => ({
                type: 'image' as const,
                mime: image.mime,
                data: image.data,
            })),
        ],
    };
}

export interface WebChatEvent {
    kind: 'text' | 'tool' | 'done' | 'cancelled' | 'error';
    id?: string;
    text?: string;
    name?: string;
    status?: string;
    detail?: string;
}

function truncate(text: string): string {
    return text.length <= TOOL_RESULT_CHARS
        ? text
        : `${text.slice(0, TOOL_RESULT_CHARS)}… (truncated)`;
}

/** Splits a `text/event-stream` body into events as they arrive. */
async function* serverEvents(
    body: ReadableStream<Uint8Array>,
): AsyncGenerator<{ event: string; data: string }> {
    const reader = body.getReader();
    const decoder = new TextDecoder();
    let buffer = '';
    let event = 'message';
    let data: string[] = [];
    while (true) {
        // oxlint-disable-next-line no-await-in-loop -- a stream is read chunk by chunk
        const { value, done } = await reader.read();
        if (done) break;
        buffer += decoder.decode(value, { stream: true });
        let newline = buffer.indexOf('\n');
        while (newline !== -1) {
            const line = buffer.slice(0, newline).replace(/\r$/, '');
            buffer = buffer.slice(newline + 1);
            newline = buffer.indexOf('\n');
            if (!line) {
                if (data.length) yield { event, data: data.join('\n') };
                event = 'message';
                data = [];
            } else if (line.startsWith('event:')) event = line.slice(6).trim();
            else if (line.startsWith('data:')) data.push(line.slice(5).replace(/^ /, ''));
        }
    }
    if (data.length) yield { event, data: data.join('\n') };
}

function requestBody(fields: Record<string, unknown>): RequestInit {
    return {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ ...fields, locale: i18n.global.locale.value }),
    };
}

/**
 * Replaces everything before the latest user message with the gateway's
 * summary of it, in place.
 */
async function compact(transcript: AssistantMessage[], signal: AbortSignal): Promise<void> {
    const latest = transcript.findLastIndex((message) => message.role === 'user');
    if (latest <= 0) throw new AssistantError('context_too_long', 'The message is too long');
    const response = await assistantFetch('/compact', {
        ...requestBody({ messages: transcript.slice(0, latest) }),
        signal,
    });
    const result = (await response.json()) as {
        summary: string;
        usage?: { balance?: number };
    };
    if (typeof result.usage?.balance === 'number') updateAssistantBalance(result.usage.balance);
    transcript.splice(0, latest, { role: 'summary', content: result.summary });
}

interface Round {
    text: string;
    calls: AssistantToolCall[];
    stop: string;
}

async function runRound(
    transcript: AssistantMessage[],
    round: number,
    signal: AbortSignal,
    emit: (event: WebChatEvent) => void,
): Promise<Round> {
    const tools = await localTools();
    let response: Response;
    try {
        response = await assistantFetch('/turns', {
            ...requestBody({ messages: transcript, tools }),
            signal,
        });
    } catch (error) {
        if (!(error instanceof AssistantError && error.code === 'context_too_long')) throw error;
        await compact(transcript, signal);
        response = await assistantFetch('/turns', {
            ...requestBody({ messages: transcript, tools }),
            signal,
        });
    }
    if (!response.body) throw new AssistantError('upstream_error', 'Empty response stream');
    const result: Round = { text: '', calls: [], stop: '' };
    for await (const { event, data } of serverEvents(response.body)) {
        let payload: Record<string, unknown>;
        try {
            payload = JSON.parse(data) as Record<string, unknown>;
        } catch {
            continue;
        }
        if (event === 'text_delta' && typeof payload.text === 'string') {
            result.text += payload.text;
            emit({ kind: 'text', id: `r${round}-text`, text: result.text });
        } else if (event === 'tool_call') {
            result.calls.push(payload as unknown as AssistantToolCall);
        } else if (event === 'usage') {
            if (typeof payload.balance === 'number') updateAssistantBalance(payload.balance);
        } else if (event === 'done') {
            result.stop = String(payload.stop ?? 'end_turn');
        } else if (event === 'error') {
            throw new AssistantError(
                String(payload.code ?? 'upstream_error'),
                String(payload.message ?? ''),
            );
        }
    }
    if (!result.stop) throw new AssistantError('upstream_error', 'The response ended early');
    return result;
}

/**
 * Answers the user message at the end of `transcript`, running tool rounds
 * until the assistant finishes. The transcript grows in place, so the caller
 * can store whatever was completed even if the turn fails.
 */
export async function runWebChatTurn(
    transcript: AssistantMessage[],
    signal: AbortSignal,
    emit: (event: WebChatEvent) => void,
): Promise<void> {
    for (let round = 0; round < MAX_ROUNDS; round++) {
        // oxlint-disable-next-line no-await-in-loop -- each round sends the previous round's tool results
        const { text, calls, stop } = await runRound(transcript, round, signal, emit);
        transcript.push({
            role: 'assistant',
            content: text ? [{ type: 'text', text }] : [],
            ...(calls.length ? { tool_calls: calls } : {}),
        });
        if (stop !== 'tool_calls' || !calls.length) break;
        for (const call of calls) {
            const id = `r${round}-${call.id}`;
            emit({ kind: 'tool', id, name: call.name, status: 'running' });
            try {
                // Tools run in call order: later calls may depend on earlier edits.
                // oxlint-disable-next-line no-await-in-loop
                const result = await wasmCallTool<unknown>(call.name, call.arguments ?? {});
                const content = truncate(
                    typeof result === 'string' ? result : JSON.stringify(result),
                );
                emit({
                    kind: 'tool',
                    id,
                    name: call.name,
                    status: 'done',
                    detail: content.slice(0, 240),
                });
                transcript.push({ role: 'tool', tool_call_id: call.id, content });
            } catch (error) {
                const detail = error instanceof Error ? error.message : String(error);
                emit({ kind: 'tool', id, name: call.name, status: 'error', detail });
                transcript.push({
                    role: 'tool',
                    tool_call_id: call.id,
                    content: JSON.stringify({ error: detail }),
                    is_error: true,
                });
            }
            if (signal.aborted) throw new DOMException('Aborted', 'AbortError');
        }
    }
    emit({ kind: 'done' });
}

/**
 * Drops a trailing assistant message whose tool calls did not all get
 * results (the turn was stopped or failed mid-round), so the next request is
 * well formed.
 */
export function settleTranscript(transcript: AssistantMessage[]): void {
    const last = transcript.findLastIndex((message) => message.role === 'assistant');
    if (last === -1) return;
    const message = transcript[last];
    if (message.role !== 'assistant' || !message.tool_calls?.length) return;
    const answered = new Set(
        transcript
            .slice(last + 1)
            .flatMap((item) => (item.role === 'tool' ? [item.tool_call_id] : [])),
    );
    if (message.tool_calls.every((call) => answered.has(call.id))) return;
    transcript.splice(last);
}
