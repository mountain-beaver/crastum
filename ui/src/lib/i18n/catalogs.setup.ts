// Unit tests change the language in the middle of a test: every catalog is read before them.
import { loadCatalog } from './catalogs'
import { LANGUAGES } from './languages'

await Promise.all(LANGUAGES.map((l) => loadCatalog(l.code)))
