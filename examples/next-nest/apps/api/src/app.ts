import "reflect-metadata";
import { INestApplication } from "@nestjs/common";
import { NestFactory } from "@nestjs/core";
import { AppModule } from "./app.module";

/**
 * Crée l'application, sans l'écouter (les tests choisissent le port).
 *
 * CORS : le site web et, plus tard, l'app mobile (schéma local de la coque) appellent
 * l'API depuis une autre origine. Les origines viennent de `CORS_ORIGINES`, séparées
 * par des virgules (RFC 0003, « NestJS : l'API reste sur le serveur »).
 */
export async function creerApp(): Promise<INestApplication> {
  const app = await NestFactory.create(AppModule, { logger: ["error", "warn"] });
  const origines = (process.env.CORS_ORIGINES ?? "http://localhost:3000")
    .split(",")
    .map((o) => o.trim())
    .filter(Boolean);
  app.enableCors({ origin: origines });
  return app;
}
