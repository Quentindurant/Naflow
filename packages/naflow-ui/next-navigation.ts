// `import { useRouter, useParams, usePathname } from "next/navigation"` dans une app
// Naflow : la navigation de @naflow/ui (RFC 0006). `naflow` fait pointer
// `next/navigation` ici (alias esbuild, `paths` du tsconfig). Ce qui n'a pas de sens
// sans serveur (`redirect` côté serveur, `cookies()`…) n'est pas fourni : la compilation
// le signale.
export { useParams, usePathname, useRouter } from "./index";
