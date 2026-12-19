import { Controller, Get, Param } from "@nestjs/common";
import { Produit, ProduitsService } from "./produits.service";

@Controller("produits")
export class ProduitsController {
  constructor(private readonly service: ProduitsService) {}

  @Get()
  tous(): Produit[] {
    return this.service.tous();
  }

  @Get(":id")
  un(@Param("id") id: string): Produit {
    return this.service.un(id);
  }
}
