// Types of a translated catalog. English is the source: it owns the keys. A counted message has
// `.one` and `.other` in English and all four plural categories in Russian.
import type { PluralForm } from './languages'

/** Message families written as `<base>.one` and `<base>.other`. */
export type PluralBase<A> = {
  [K in keyof A]: K extends `${infer B}.one` ? (`${B}.other` extends keyof A ? B : never) : never
}[keyof A]

/** The Russian side of one English file: the same keys, with every plural form of counted messages. */
export type Russian<A> = {
  [K in Exclude<keyof A, `${PluralBase<A>}.one` | `${PluralBase<A>}.other`>]: string
} & { [K in `${PluralBase<A>}.${PluralForm}`]: string }

/** One file of a language that has the two plural forms of English (de, es, pt-BR): the same keys. */
export type Translated<A> = { [K in keyof A]: string }
