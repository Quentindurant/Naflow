import { notFound } from "next/navigation";
import { produit, produits } from "@/lib/produits";

// Route dynamique AVEC generateStaticParams : chaque produit est généré au build, donc
// embarquable.
export function generateStaticParams() {
  return produits.map((p) => ({ id: p.id }));
}

export const dynamicParams = false;

export default async function FicheProduit({ params }: { params: Promise<{ id: string }> }) {
  const p = produit((await params).id);
  if (!p) notFound();
  return (
    <main>
      <h1>{p.nom}</h1>
      <p>{p.description}</p>
    </main>
  );
}
