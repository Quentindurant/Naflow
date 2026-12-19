// Ce que `next build` a décidé pour chaque route (`npm run build` d'abord). C'est la
// vérité de référence du futur analyseur de compatibilité (B-013, RFC 0003) : les routes
// pré-rendues sont embarquables, les autres restent sur le serveur.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { spawn } from "node:child_process";
import { createServer } from "node:net";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);

const lire = (fichier) => JSON.parse(readFileSync(new URL(`../.next/${fichier}`, import.meta.url)));

test("routes pré-rendues au build (embarquables)", () => {
  const { routes, dynamicRoutes } = lire("prerender-manifest.json");
  const prerendues = Object.keys(routes).filter((r) => !r.startsWith("/_"));
  assert.deepEqual(prerendues.sort(), [
    "/",
    "/contact",
    "/produits",
    "/produits/baguette",
    "/produits/croissant",
    "/produits/eclair",
  ]);
  assert.deepEqual(Object.keys(dynamicRoutes), ["/produits/[id]"], "generateStaticParams");
});

test("routes rendues par le serveur (connectées)", () => {
  const { routes } = lire("prerender-manifest.json");
  const toutes = Object.values(lire("app-path-routes-manifest.json")).filter((r) => !r.startsWith("/_"));
  const serveur = toutes.filter((r) => !(r in routes) && r !== "/produits/[id]");
  assert.deepEqual(serveur.sort(), ["/api/sante", "/commandes/[id]", "/compte"]);
});

// Le serveur Next.js construit, sur un port libre.
let serveur;
let base;

before(async () => {
  const port = await new Promise((ok) => {
    const s = createServer().listen(0, "127.0.0.1", () => {
      const { port } = s.address();
      s.close(() => ok(port));
    });
  });
  base = `http://127.0.0.1:${port}`;
  serveur = spawn(process.execPath, [require.resolve("next/dist/bin/next"), "start", "-H", "127.0.0.1", "-p", String(port)], {
    cwd: new URL("..", import.meta.url),
    env: { ...process.env, NEXT_TELEMETRY_DISABLED: "1" },
    stdio: ["ignore", "ignore", "inherit"],
  });
  for (let essai = 0; essai < 100; essai++) {
    try {
      await fetch(`${base}/api/sante`);
      return;
    } catch {
      await new Promise((ok) => setTimeout(ok, 100));
    }
  }
  throw new Error("le serveur Next.js n'a pas démarré");
});

after(() => serveur?.kill());

test("serveur : route API, cookie lu à chaque requête, commande inconnue au build", async () => {
  const sante = await (await fetch(`${base}/api/sante`)).json();
  assert.equal(sante.ok, true);
  const anonyme = await (await fetch(`${base}/compte`)).text();
  assert.match(anonyme, /Pas connecté/);
  const connecte = await (await fetch(`${base}/compte`, { headers: { Cookie: "session=abc" } })).text();
  assert.match(connecte, /Connecté\./);
  const commande = await (await fetch(`${base}/commandes/1234`)).text();
  assert.match(commande, /Commande n° (<!-- -->)?1234/);
});

test("pages embarquées : HTML complet, manifeste web pour `naflow web`", async () => {
  const fiche = await (await fetch(`${base}/produits/eclair`)).text();
  assert.match(fiche, /Éclair au chocolat/);
  assert.match(fiche, /rel="manifest" href="\/manifest.webmanifest"/);
  const manifeste = await (await fetch(`${base}/manifest.webmanifest`)).json();
  assert.deepEqual(
    manifeste.icons.map((i) => i.purpose),
    ["any", "maskable"],
  );
  assert.equal((await fetch(`${base}/produits/pain-de-mie`)).status, 404, "dynamicParams = false");
});
