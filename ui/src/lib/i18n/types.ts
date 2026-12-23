// Types of a translated catalog. English is the source: it owns the keys. A counted message has
// `.one` and `.other` in English and all four plural categories in Russian.

/** Message families written as `<base>.one` and `<base>.other`. */
export type PluralBase<A> = {
  [K in keyof A]: K extends `${infer B}.one` ? (`${B}.other` extends keyof A ? B : never) : never
}[keyof A]

export type RussianForm = 'one' | 'few' | 'many' | 'other'

/** The Russian side of one English file: the same keys, with every plural form of counted messages. */
export type Russian<A> = {
  [K in Exclude<keyof A, `${PluralBase<A>}.one` | `${PluralBase<A>}.other`>]: string
} & { [K in `${PluralBase<A>}.${RussianForm}`]: string }
