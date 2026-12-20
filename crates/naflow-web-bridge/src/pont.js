// Pont window.naflow, injecté par la coque web dans le cadre principal de chaque page du
// périmètre de l'app (naflow-web-bridge, B-064b). Il ne fait que transporter des messages :
// toutes les vérifications (origine, taille, forme, liste blanche) sont faites en Rust.
//
// L'app envoie ensuite un port de messages (postWebMessage, réservé à l'origine du site).
// On n'accepte qu'un port venu de l'app (`source` nul : jamais une autre fenêtre ni un
// iframe). Un nouveau port de l'app remplace le précédent : une page restaurée depuis
// l'historique (bfcache) garde son script mais reçoit un nouveau port.
(function () {
  "use strict";
  if (window.naflow) return;
  var port = null;
  var next = 1;
  var pending = {};
  var waiting = [];
  var markReady;
  var ready = new Promise(function (resolve) { markReady = resolve; });

  function call(method, params) {
    return new Promise(function (resolve, reject) {
      var id = next++;
      pending[id] = { resolve: resolve, reject: reject };
      var message = JSON.stringify({ id: id, method: String(method), params: params === undefined ? null : params });
      if (port) port.postMessage(message);
      else waiting.push(message);
    });
  }

  function receive(event) {
    var reply;
    try { reply = JSON.parse(event.data); } catch (e) { return; }
    var entry = reply && pending[reply.id];
    if (!entry) return;
    delete pending[reply.id];
    if ("ok" in reply) {
      entry.resolve(reply.ok);
    } else {
      var error = new Error(reply.error && reply.error.message);
      error.code = reply.error && reply.error.code;
      entry.reject(error);
    }
  }

  window.addEventListener("message", function (event) {
    if (event.source !== null || event.data !== "naflow:port" || !event.ports || event.ports.length !== 1) return;
    if (port) port.close();
    port = event.ports[0];
    port.onmessage = receive;
    waiting.splice(0).forEach(function (message) { port.postMessage(message); });
    markReady();
    window.dispatchEvent(new Event("naflowready"));
  });

  Object.defineProperty(window, "naflow", {
    value: Object.freeze({ call: call, ready: ready }),
    writable: false,
    configurable: false,
  });
})();
