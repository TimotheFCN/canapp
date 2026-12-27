import { createContext, useContext } from 'react'
import { en, enGenreRows, enGenres } from './en'
import { fr, frGenreRows, frGenres } from './fr'

export const languages = { en, fr }
export type Language = keyof typeof languages
export const isLanguage = (l: string): l is Language => l in languages
export const deviceLanguage = (): Language => navigator.languages.map((l) => l.slice(0, 2)).find(isLanguage) ?? 'en'

const capital = (s: string, language: string) => s.charAt(0).toLocaleUpperCase(language) + s.slice(1)

/** What is spoken in films for a market, where that is not its own code. */
const TONGUES: Record<string, string> = {
  us: 'en',
  uk: 'en',
  latam: 'es',
  br: 'pt',
  at: 'de',
  jp: 'ja',
  kr: 'ko',
  cn: 'zh',
  al: 'sq',
  cz: 'cs',
  dk: 'da',
  ee: 'et',
  gr: 'el',
  il: 'he',
  rs: 'sr',
  se: 'sv',
  si: 'sl',
  ua: 'uk',
  ir: 'fa',
  pk: 'ur',
  vn: 'vi',
}
/** Where several are, or whose code means something else as a language. */
const MIXED = ['be', 'ch', 'ca', 'af', 'exyu', 'in']

const genres = { en: enGenres, fr: frGenres }
const genreRows = { en: enGenreRows, fr: frGenreRows }

/** Texts, names and times in one language. */
export function createI18n(language: Language) {
  // Alone, "en" is American: 08:45 PM.
  const locale = language === 'en' ? 'en-GB' : language
  const time = new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit' })
  const exact = new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit', second: '2-digit' })
  const regions = new Intl.DisplayNames(locale, { type: 'region' })
  const spoken = new Intl.DisplayNames(locale, { type: 'language' })
  const ago = new Intl.RelativeTimeFormat(locale, { numeric: 'auto' })
  const date = new Intl.DateTimeFormat(locale, { weekday: 'short', day: 'numeric' })
  // Areas that are not countries, or not under their official code.
  const area: Record<string, () => string> = {
    uk: () => regions.of('GB')!,
    en: () => capital(spoken.of('en')!, language),
    ar: () => capital(spoken.of('ar')!, language),
    latam: () => regions.of('419')!,
    af: () => languages[language].africa,
    other: () => languages[language].elsewhere,
    exyu: () => 'Ex-Yu',
  }
  /** A day, from its midnight: "Yesterday", "Thu 24". */
  const day = (midnight: number) => {
    const days = Math.round((midnight * 1000 - new Date().setHours(0, 0, 0, 0)) / 86_400_000)
    return capital(Math.abs(days) < 2 ? ago.format(days, 'day') : date.format(midnight * 1000), language)
  }
  const market = (id: string) => area[id]?.() ?? regions.of(id.toUpperCase()) ?? id
  return {
    ...languages[language],
    language,
    day,
    genre: (id: string) => genres[language][id as keyof typeof enGenres] ?? capital(id, language),
    /** Of a row: "Action films". */
    genreRow: (id: string, series: boolean) => genreRows[language][id]?.[series ? 1 : 0] ?? capital(id, language),
    market,
    /** The language of the films made for a market, or its name if there are several. */
    tongue: (id: string) => (MIXED.includes(id) ? market(id) : capital(spoken.of(TONGUES[id] ?? id) ?? id, language)),
    spoken: (code: string) => capital(spoken.of(code) ?? code, language),
    number: (n: number) => n.toLocaleString(locale),
    time: (seconds: number) => time.format(seconds * 1000),
    /** To the second, and with its day unless it is today: "Yesterday 20:45:12". */
    moment: (seconds: number) => {
      const midnight = new Date(seconds * 1000).setHours(0, 0, 0, 0)
      return [midnight !== new Date().setHours(0, 0, 0, 0) && day(midnight / 1000), exact.format(seconds * 1000)]
        .filter(Boolean)
        .join(' ')
    },
    /** Of a file: "9.9 Mbit/s". */
    rate: (kbps: number) => `${(kbps / 1000).toLocaleString(locale, { maximumFractionDigits: 1 })} Mbit/s`,
    ago: (seconds: number) => {
      const minutes = Math.round((seconds - Date.now() / 1000) / 60)
      if (minutes > -1) return languages[language].justNow
      if (minutes > -60) return ago.format(minutes, 'minute')
      return minutes > -1440
        ? ago.format(Math.round(minutes / 60), 'hour')
        : ago.format(Math.round(minutes / 1440), 'day')
    },
  }
}

export type I18n = ReturnType<typeof createI18n>

export const I18nContext = createContext<I18n | null>(null)

/** The texts and formats of the language this person reads. */
export function useI18n(): I18n {
  const i18n = useContext(I18nContext)
  if (!i18n) throw new Error('used outside of the app')
  return i18n
}
