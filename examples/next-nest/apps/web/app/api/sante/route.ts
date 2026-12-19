// Route API de Next.js : du code serveur, qui reste sur le serveur.
export const dynamic = "force-dynamic";

export function GET() {
  return Response.json({ ok: true, heure: new Date().toISOString() });
}
