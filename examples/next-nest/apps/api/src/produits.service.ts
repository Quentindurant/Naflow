import { Injectable, NotFoundException } from "@nestjs/common";

export interface Produit {
  id: string;
  nom: string;
  prixCentimes: number;
}

/** Catalogue en mémoire : l'exemple n'a pas de base de données. */
@Injectable()
export class ProduitsService {
  private readonly produits: Produit[] = [
    { id: "baguette", nom: "Baguette tradition", prixCentimes: 130 },
    { id: "croissant", nom: "Croissant au beurre", prixCentimes: 120 },
    { id: "eclair", nom: "Éclair au chocolat", prixCentimes: 290 },
  ];

  tous(): Produit[] {
    return this.produits;
  }

  un(id: string): Produit {
    const produit = this.produits.find((p) => p.id === id);
    if (!produit) throw new NotFoundException(`produit inconnu : ${id}`);
    return produit;
  }
}
