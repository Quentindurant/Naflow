// Une page qui appelle `fetch` comme dans un navigateur, sans l'importer (B-106f).
import { Text, effect, signal } from "@naflow/ui";

interface Produit {
  prix: string;
}

async function charger(id: string, jeton: string): Promise<Produit> {
  const entetes = new Headers({ Authorization: `Bearer ${jeton}` });
  entetes.set("Accept", "application/json");
  const options: RequestInit = { method: "GET", headers: entetes };
  const r: Response = await fetch(`https://api.boulangerie.fr/produits/${id}`, options);
  if (!r.ok) throw new Error(`HTTP ${r.status} (${r.headers.get("content-type") ?? "?"})`);
  return r.json<Produit>();
}

export default function Prix() {
  const prix = signal("…");
  effect(() => {
    charger("baguette", "jeton")
      .then((p) => prix.set(p.prix))
      .catch(() => prix.set("prix indisponible"));
    fetch("https://api.boulangerie.fr/stock", { method: "POST", body: JSON.stringify({ n: 1 }) }).then((r) => r.text());
  });
  return <Text>{() => `Baguette : ${prix.get()}`}</Text>;
}
