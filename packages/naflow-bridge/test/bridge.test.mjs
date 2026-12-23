// Tests de @naflow/bridge dans Node : sans fenêtre (rendu serveur), dans un navigateur
// simulé, et dans l'app avec le VRAI script du pont (crates/naflow-web-bridge/src/pont.js)
// relié à un faux côté natif qui répond comme le pont Rust.
import { test, afterEach } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const PONT = readFileSync(new URL("../../../crates/naflow-web-bridge/src/pont.js", import.meta.url), "utf8");
let instance = 0;

/** Une copie neuve du module (son état ne passe pas d'un test à l'autre). */
const charger = () => import(`../index.js?essai=${instance++}`);

afterEach(() => {
  delete globalThis.window;
});

/** Une fenêtre de navigateur simulée. */
function fenetre(userAgent, extra = {}) {
  const w = new EventTarget();
  w.navigator = { userAgent, ...extra.navigator };
  w.open = extra.open;
  globalThis.window = w;
  return w;
}

test("sans fenêtre (rendu serveur) : rien n'est appelé, replis", async () => {
  const pont = await charger();
  assert.equal(pont.isNaflow(), false);
  assert.equal(await pont.ready(), false);
  assert.equal((await pont.device.info()).platform, "web");
  await pont.haptics.impact("light");
  assert.equal(await pont.linking.getInitialURL(), null);
  await assert.rejects(pont.call("fichiers.lire"), (e) => e.code === "unknown_method");
});

test("navigateur : API web quand elles existent, liens dangereux refusés", async () => {
  const vibrations = [];
  const ouverts = [];
  const copies = [];
  fenetre("Mozilla/5.0 Chrome/140", {
    navigator: {
      vibrate: (p) => vibrations.push(p),
      clipboard: { writeText: async (t) => copies.push(t) },
    },
    open: (url, cible, options) => ouverts.push([url, cible, options]),
  });
  const pont = await charger();
  assert.equal(pont.isNaflow(), false);
  await pont.haptics.impact("heavy");
  await pont.haptics.selection();
  assert.deepEqual(vibrations, [40, 5]);
  await pont.clipboard.setString("code promo");
  assert.deepEqual(copies, ["code promo"]);
  await pont.linking.openURL("https://boulangerie.fr/carte");
  assert.deepEqual(ouverts, [["https://boulangerie.fr/carte", "_blank", "noopener"]]);
  for (const lien of ["javascript:alert(1)", "data:text/html,x", "file:///etc/passwd", "pas un lien"]) {
    await assert.rejects(pont.linking.openURL(lien), (e) => e.code === "failed", lien);
  }
  assert.equal(ouverts.length, 1);
  // Navigateur sans vibreur ni presse-papiers : pas d'erreur pour la vibration ;
  // refus explicite pour la copie.
  fenetre("Mozilla/5.0 Firefox/150");
  const nu = await charger();
  await nu.haptics.notification("error");
  await assert.rejects(nu.clipboard.setString("x"), (e) => e.code === "failed");
  assert.equal(await nu.permissions.request("camera"), "undetermined", "sans API Permissions");
});

test("navigateur : état des permissions par l'API Permissions", async () => {
  const demandes = [];
  const etats = { camera: "granted", geolocation: "prompt", notifications: "denied" };
  fenetre("Mozilla/5.0 Chrome/140", {
    navigator: {
      permissions: {
        query: async ({ name }) => {
          demandes.push(name);
          if (!(name in etats)) throw new TypeError("permission inconnue du navigateur");
          return { state: etats[name] };
        },
      },
    },
  });
  const pont = await charger();
  assert.equal(await pont.permissions.status("camera"), "granted");
  assert.equal(await pont.permissions.request("location"), "undetermined", "prompt");
  assert.equal(await pont.permissions.status("notifications"), "denied");
  assert.equal(await pont.permissions.status("contacts"), "undetermined", "inconnue du navigateur");
  assert.deepEqual(demandes, ["camera", "geolocation", "notifications", "contacts"]);
});

test("dans l'app : appels par le vrai script du pont, réponses et refus", async () => {
  const w = fenetre("Mozilla/5.0 (Linux; Android 14) Chrome/140 Mobile Naflow");
  const pont = await charger();
  // Avant l'injection du script : l'app est déjà reconnue (user-agent), les appels attendent.
  assert.equal(pont.isNaflow(), true);
  const appareil = pont.device.info();
  const vibration = pont.haptics.impact("light");

  // La coque injecte le script puis donne le port (source nulle, comme postWebMessage).
  vm.runInContext(PONT, vm.createContext({ window: w, Promise, JSON, Object, Error, Event, String }));
  const { port1, port2 } = new MessageChannel();
  const recus = [];
  port1.onmessage = (event) => {
    const m = JSON.parse(event.data);
    recus.push([m.method, m.params]);
    const reponses = {
      "device.info": { ok: { platform: "android", displayName: "Pixel" } },
      "haptics.impact": { ok: null },
      "clipboard.setString": { error: { code: "not_allowed", message: "non ouverte au site" } },
      "permissions.request": { ok: "granted" },
    };
    const repondre = () => port1.postMessage(JSON.stringify({ id: m.id, ...reponses[m.method] }));
    // La demande de permission répond plus tard (l'utilisateur répond à la fenêtre du
    // système) : les autres réponses passent avant.
    if (m.method === "permissions.request") setTimeout(repondre, 30);
    else repondre();
  };
  w.dispatchEvent(new MessageEvent("message", { data: "naflow:port", source: null, ports: [port2] }));

  assert.equal(await pont.ready(), true);
  assert.equal((await appareil).platform, "android");
  assert.equal(await vibration, null);
  await assert.rejects(pont.clipboard.setString("x"), (e) => e.code === "not_allowed");
  // Réponse différée, rendue à la bonne promesse même si une autre arrive avant.
  const camera = pont.permissions.request("camera");
  assert.equal((await pont.device.info()).platform, "android");
  assert.equal(await camera, "granted");
  assert.deepEqual(recus, [
    ["device.info", null],
    ["haptics.impact", "light"],
    ["clipboard.setString", "x"],
    ["permissions.request", "camera"],
    ["device.info", null],
  ]);
  port1.close();
});
