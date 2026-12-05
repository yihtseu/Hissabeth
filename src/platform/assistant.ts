/**
 * The hosted assistant's account side for the PWA: discovery, OAuth sign-in
 * with PKCE, tokens, balance, and authenticated requests to the gateway API.
 * The contract is docs/assistant-protocol.md.
 */
import { ref } from 'vue';
import { kvGet, kvSet } from './storage';
import { openExternalUrl } from './files';

const PROTOCOL = 1;
const TOKENS_KEY = 'assistant_tokens';
const PENDING_KEY = 'hissabeth-assistant-sign-in';

/** Gateway origin fixed at build time; empty disables the assistant. */
export const ASSISTANT_GATEWAY = (import.meta.env.VITE_HISSABETH_GATEWAY_URL ?? '')
    .trim()
    .replace(/\/+$/, '');

interface Discovery {
    protocols: number[];
    api: string;
    authorize: string;
    token: string;
    revoke?: string;
    console: string;
    client_id: string;
    pricing?: string;
    privacy?: string;
}

interface Tokens {
    access: string;
    refresh: string;
    /** Milliseconds since the epoch. */
    expiresAt: number;
}

export interface AssistantAccount {
    account: { id: string; name?: string; email?: string };
    credits: { balance: number; grants?: { amount: number; expires_at?: string }[] };
}

export type AssistantStatus = 'loading' | 'unavailable' | 'signed-out' | 'signed-in';

export const assistantStatus = ref<AssistantStatus>(ASSISTANT_GATEWAY ? 'loading' : 'unavailable');
export const assistantAccount = ref<AssistantAccount | null>(null);
/** Why the last sign-in or account request failed, for the panel. */
export const assistantError = ref('');

/** A refusal from the gateway, with the protocol's error code. */
export class AssistantError extends Error {
    constructor(
        readonly code: string,
        message: string,
        readonly status = 0,
    ) {
        super(message || code);
        this.name = 'AssistantError';
    }
}

let discovery: Discovery | null = null;
let tokens: Tokens | null = null;
let refreshing: Promise<boolean> | null = null;
let started: Promise<void> | null = null;

function describe(error: unknown): string {
    return error instanceof Error ? error.message : String(error);
}

function redirectUri(): string {
    return `${location.origin}/`;
}

function base64Url(bytes: Uint8Array): string {
    let text = '';
    for (const byte of bytes) text += String.fromCharCode(byte);
    return btoa(text).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

function randomToken(): string {
    return base64Url(crypto.getRandomValues(new Uint8Array(32)));
}

async function challenge(verifier: string): Promise<string> {
    const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(verifier));
    return base64Url(new Uint8Array(digest));
}

async function discover(): Promise<Discovery> {
    if (discovery) return discovery;
    const response = await fetch(`${ASSISTANT_GATEWAY}/.well-known/hissabeth-assistant`);
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    const document = (await response.json()) as Discovery;
    if (!document.protocols?.includes(PROTOCOL))
        throw new AssistantError('client_outdated', 'Unsupported assistant protocol');
    discovery = document;
    return document;
}

async function storeTokens(next: Tokens | null): Promise<void> {
    tokens = next;
    await kvSet(TOKENS_KEY, next);
}

async function requestTokens(form: Record<string, string>): Promise<Tokens> {
    const service = await discover();
    const response = await fetch(service.token, {
        method: 'POST',
        headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
        body: new URLSearchParams({ ...form, client_id: service.client_id }),
    });
    const body = (await response.json().catch(() => ({}))) as {
        access_token?: string;
        refresh_token?: string;
        expires_in?: number;
        error?: string;
        error_description?: string;
    };
    if (!response.ok || !body.access_token || !body.refresh_token)
        throw new AssistantError(
            body.error || 'unauthorized',
            body.error_description || body.error || `HTTP ${response.status}`,
            response.status,
        );
    return {
        access: body.access_token,
        refresh: body.refresh_token,
        expiresAt: Date.now() + (body.expires_in ?? 3600) * 1000,
    };
}

/** Exchanges the refresh token once at a time; false means sign in again. */
function refreshTokens(): Promise<boolean> {
    refreshing ??= (async () => {
        const current = tokens;
        if (!current) return false;
        try {
            await storeTokens(
                await requestTokens({
                    grant_type: 'refresh_token',
                    refresh_token: current.refresh,
                }),
            );
            return true;
        } catch (error) {
            // Only a refused grant ends the session; a network failure may pass.
            if (error instanceof AssistantError && error.status >= 400 && error.status < 500) {
                await storeTokens(null);
                assistantAccount.value = null;
                assistantStatus.value = 'signed-out';
            }
            return false;
        } finally {
            refreshing = null;
        }
    })();
    return refreshing;
}

/** Finishes a sign-in the console redirected back with, if this load is one. */
async function completeSignIn(): Promise<void> {
    const params = new URLSearchParams(location.search);
    const state = params.get('state');
    if (!state || (!params.has('code') && !params.has('error'))) return;
    const pending = JSON.parse(sessionStorage.getItem(PENDING_KEY) ?? 'null') as {
        state: string;
        verifier: string;
    } | null;
    if (pending?.state !== state) return;
    sessionStorage.removeItem(PENDING_KEY);
    const code = params.get('code');
    const refused = params.get('error_description') || params.get('error');
    for (const key of ['code', 'state', 'error', 'error_description', 'iss']) params.delete(key);
    const query = params.toString();
    history.replaceState(history.state, '', `${location.pathname}${query ? `?${query}` : ''}`);
    if (!code) {
        // The user declining to sign in is not an error worth showing.
        if (refused && refused !== 'access_denied') assistantError.value = refused;
        return;
    }
    await storeTokens(
        await requestTokens({
            grant_type: 'authorization_code',
            code,
            redirect_uri: redirectUri(),
            code_verifier: pending.verifier,
        }),
    );
}

/** Loads the assistant's account state once per page. */
export function initAssistant(): Promise<void> {
    started ??= (async () => {
        if (!ASSISTANT_GATEWAY) return;
        try {
            await discover();
        } catch (error) {
            assistantError.value = describe(error);
            assistantStatus.value = 'unavailable';
            return;
        }
        try {
            tokens = (await kvGet<Tokens | null>(TOKENS_KEY)) ?? null;
            await completeSignIn();
        } catch (error) {
            assistantError.value = describe(error);
        }
        if (!tokens) {
            assistantStatus.value = 'signed-out';
            return;
        }
        assistantStatus.value = 'signed-in';
        await refreshAssistantAccount();
    })();
    return started;
}

/** Sends the user to the console to sign in; the page returns with a code. */
export async function signInAssistant(): Promise<void> {
    assistantError.value = '';
    try {
        const service = await discover();
        const verifier = randomToken();
        const state = randomToken();
        sessionStorage.setItem(PENDING_KEY, JSON.stringify({ state, verifier }));
        const url = new URL(service.authorize);
        url.search = new URLSearchParams({
            response_type: 'code',
            client_id: service.client_id,
            redirect_uri: redirectUri(),
            code_challenge: await challenge(verifier),
            code_challenge_method: 'S256',
            state,
        }).toString();
        location.assign(url.toString());
    } catch (error) {
        assistantError.value = describe(error);
    }
}

export async function signOutAssistant(): Promise<void> {
    const current = tokens;
    await storeTokens(null);
    assistantAccount.value = null;
    assistantStatus.value = 'signed-out';
    if (!current || !discovery?.revoke) return;
    await fetch(discovery.revoke, {
        method: 'POST',
        headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
        body: new URLSearchParams({ token: current.refresh, client_id: discovery.client_id }),
    }).catch(() => undefined);
}

/** Opens the console page (account, credits); `path` is relative to it. */
export async function openAssistantConsole(path = ''): Promise<void> {
    const service = await discover().catch(() => null);
    if (service) await openExternalUrl(new URL(path, `${service.console}/`).toString());
}

/**
 * Calls the gateway API with the user's token, refreshing it once when the
 * gateway answers 401. Non-2xx answers throw `AssistantError`.
 */
export async function assistantFetch(path: string, init: RequestInit = {}): Promise<Response> {
    const service = await discover();
    if (!tokens) throw new AssistantError('unauthorized', 'Not signed in', 401);
    if (tokens.expiresAt - Date.now() < 30_000) await refreshTokens();
    const send = () =>
        fetch(`${service.api}${path}`, {
            ...init,
            headers: {
                ...init.headers,
                Authorization: `Bearer ${tokens?.access ?? ''}`,
                'Hissabeth-Client': `${service.client_id}/${__APP_VERSION__}`,
            },
        });
    let response = await send();
    if (response.status === 401 && (await refreshTokens())) response = await send();
    if (response.ok) return response;
    const body = (await response.json().catch(() => ({}))) as {
        error?: { code?: string; message?: string };
    };
    if (response.status === 401) {
        await storeTokens(null);
        assistantAccount.value = null;
        assistantStatus.value = 'signed-out';
    }
    throw new AssistantError(
        body.error?.code || `http_${response.status}`,
        body.error?.message || response.statusText,
        response.status,
    );
}

export async function refreshAssistantAccount(): Promise<void> {
    try {
        const response = await assistantFetch('/me');
        assistantAccount.value = (await response.json()) as AssistantAccount;
        assistantError.value = '';
    } catch (error) {
        if (!(error instanceof AssistantError && error.status === 401))
            assistantError.value = describe(error);
    }
}

/** Applies the balance a `usage` event or compaction reported. */
export function updateAssistantBalance(balance: number): void {
    if (assistantAccount.value) assistantAccount.value.credits.balance = balance;
}
