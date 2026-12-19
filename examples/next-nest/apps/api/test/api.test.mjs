// Tests de bout en bout de l'API compilée (`npm run build` d'abord) : vrai serveur HTTP
// sur un port libre, vraies requêtes.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
process.env.CORS_ORIGINES = "http://localhost:3000,https://boulangerie.example";
const { creerApp } = require("../dist/app.js");

let app;
let base;

before(async () => {
  app = await creerApp();
  await app.listen(0, "127.0.0.1");
  base = `http://127.0.0.1:${app.getHttpServer().address().port}`;
});

after(async () => {
  await app.close();
});

test("liste des produits", async () => {
  const reponse = await fetch(`${base}/produits`);
  assert.equal(reponse.status, 200);
  const produits = await reponse.json();
  assert.deepEqual(
    produits.map((p) => p.id),
    ["baguette", "croissant", "eclair"],
  );
});

test("un produit, puis un produit inconnu", async () => {
  const croissant = await (await fetch(`${base}/produits/croissant`)).json();
  assert.equal(croissant.nom, "Croissant au beurre");
  assert.equal(croissant.prixCentimes, 120);
  const inconnu = await fetch(`${base}/produits/pain-de-mie`);
  assert.equal(inconnu.status, 404);
});

test("CORS : origine autorisée, origine refusée", async () => {
  const autorisee = await fetch(`${base}/produits`, { headers: { Origin: "https://boulangerie.example" } });
  assert.equal(autorisee.headers.get("access-control-allow-origin"), "https://boulangerie.example");
  const refusee = await fetch(`${base}/produits`, { headers: { Origin: "https://ailleurs.example" } });
  assert.equal(refusee.headers.get("access-control-allow-origin"), null);
});
