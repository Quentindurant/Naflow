import Link from "next/link";
import { produits } from "@/lib/produits";
import { Ajouter } from "./ajouter";
import { Prix } from "./prix";

// Page statique ; les prix viennent de l'API NestJS, côté client.
export default function Produits() {
  return (
    <main>
      <h1>Nos produits</h1>
      <ul>
        {produits.map((p) => (
          <li key={p.id}>
            <Link href={`/produits/${p.id}`}>{p.nom}</Link> — <Prix id={p.id} /> <Ajouter nom={p.nom} />
          </li>
        ))}
      </ul>
    </main>
  );
}
