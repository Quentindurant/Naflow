// Tests du script window.naflow (src/pont.js) dans Node, qui a les mêmes MessageChannel,
// MessageEvent et EventTarget qu'un navigateur. Lancé par `cargo test -p naflow-web-bridge
// -- --ignored` (test `script_du_pont_dans_node`), comme en CI.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const SCRIPT = readFileSync(new URL("../src/pont.js", import.meta.url), "utf8");

/** Une page : sa fenêtre, avec le script injecté. */
function page() {
  const window = new EventTarget();
  const context = vm.createContext({ window, Promise, JSON, Object, Error, Event, String });
  vm.runInContext(SCRIPT, context);
  return window;
}

/** Côté app : un port qui répond comme le pont Rust (ok pour device.info, refus sinon). */
function app(window, { source = null, data = "naflow:port" } = {}) {
  const { port1, port2 } = new MessageChannel();
  const recus = [];
  port1.onmessage = (event) => {
    const message = JSON.parse(event.data);
    recus.push(message);
    const reponse =
      message.method === "device.info"
        ? { id: message.id, ok: { platform: "android" } }
        : { id: message.id, error: { code: "not_allowed", message: "non ouverte au site" } };
    port1.postMessage(JSON.stringify(reponse));
  };
  window.dispatchEvent(new MessageEvent("message", { data, source, ports: [port2] }));
  return { recus, fermer: () => port1.close() };
}

test("appels avant et après l'arrivée du port, réponses et refus", async () => {
  const window = page();
  const avant = window.naflow.call("device.info");
  let pret = false;
  window.addEventListener("naflowready", () => (pret = true));
  const cote_app = app(window);
  assert.deepEqual(await avant, { platform: "android" }, "appel en attente envoyé à l'arrivée du port");
  assert.equal(pret, true);
  await window.naflow.ready;
  await assert.rejects(window.naflow.call("clipboard.getString"), (e) => e.code === "not_allowed");
  assert.deepEqual(
    cote_app.recus.map((m) => [m.method, m.params]),
    [["device.info", null], ["clipboard.getString", null]],
  );
  assert.deepEqual(Object.keys(cote_app.recus[0]).sort(), ["id", "method", "params"]);
  cote_app.fermer();
});

test("un port qui ne vient pas de l'app est ignoré ; celui de l'app remplace l'ancien", async () => {
  const window = page();
  // Un iframe ou une autre fenêtre (source non nulle), ou un autre message : ignorés.
  // (Node n'accepte qu'un port comme `source` ; un navigateur y met la fenêtre émettrice.)
  const autre_fenetre = new MessageChannel();
  const intrus = app(window, { source: autre_fenetre.port1 });
  const autre = app(window, { data: "autre chose" });
  const vrai = app(window);
  await window.naflow.call("device.info");
  assert.equal(intrus.recus.length + autre.recus.length, 0);
  assert.equal(vrai.recus.length, 1);
  // Un nouveau port de l'app (page restaurée depuis l'historique) remplace le premier.
  const nouveau = app(window);
  await window.naflow.call("device.info");
  assert.equal(vrai.recus.length, 1);
  assert.equal(nouveau.recus.length, 1);
  for (const c of [intrus, autre, vrai, nouveau]) c.fermer();
  autre_fenetre.port1.close();
});

test("window.naflow ne peut pas être remplacé par la page", () => {
  const window = page();
  const original = window.naflow;
  // Module ES (mode strict) : l'affectation lève une erreur ; en mode non strict elle est
  // ignorée. Dans les deux cas, l'objet reste celui de l'app.
  assert.throws(() => {
    window.naflow = { call: () => "piège" };
  });
  assert.equal(window.naflow, original);
  assert.throws(() => Object.defineProperty(window, "naflow", { value: {} }));
  assert.ok(Object.isFrozen(window.naflow));
  // Script injecté deux fois (rechargement du même document) : sans effet.
  vm.runInContext(SCRIPT, vm.createContext({ window, Promise, JSON, Object, Error, Event, String }));
  assert.equal(window.naflow, original);
});
