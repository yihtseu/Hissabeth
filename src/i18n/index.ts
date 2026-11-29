import { createI18n } from 'vue-i18n';
import english from './en-US';
import chinese from './zh-CN';
export const i18n = createI18n({
    legacy: false,
    locale: 'zh-CN',
    fallbackLocale: false,
    messages: { 'en-US': english, 'zh-CN': chinese },
});
/**
 * Translate `key`. With `count`, a message written as `one | many` picks its plural form
 * (Chinese messages have a single form and ignore it).
 */
export function tr(
    key: string,
    parameters: Record<string, string | number> = {},
    count?: number,
): string {
    return count === undefined
        ? i18n.global.t(key, parameters)
        : i18n.global.t(key, parameters, count);
}
