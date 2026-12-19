// Le catalogue affiché par le site. Les prix à jour et le stock viennent de l'API NestJS.
export interface Produit {
  id: string;
  nom: string;
  description: string;
}

export const produits: Produit[] = [
  { id: "baguette", nom: "Baguette tradition", description: "Farine Label Rouge, levain naturel." },
  { id: "croissant", nom: "Croissant au beurre", description: "Beurre AOP Charentes-Poitou." },
  { id: "eclair", nom: "Éclair au chocolat", description: "Crème pâtissière au chocolat noir." },
];

export function produit(id: string): Produit | undefined {
  return produits.find((p) => p.id === id);
}

/** Adresse de l'API NestJS (`apps/api`), différente par environnement. */
export const API_URL = process.env.NEXT_PUBLIC_API_URL ?? "http://localhost:4000";
