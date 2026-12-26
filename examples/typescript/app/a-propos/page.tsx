import { Button, Col, Text } from "@naflow/ui";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";

// Un deuxième écran (« /a-propos ») : un dossier avec un page.tsx, comme Next.js. `next/link`
// et `next/navigation` s'importent comme dans Next.js ; naflow les relie à @naflow/ui.
export default function APropos() {
  const router = useRouter();
  return (
    <Col gap={12}>
      <Text size={20} bold>
        À propos
      </Text>
      <Text>{() => `Écran ${usePathname()}, rendu en natif par le noyau Rust.`}</Text>
      <Link href="/" replace color="#5B3CC4">
        Revenir à l'accueil
      </Link>
      <Button variant="tonal" onClick={() => router.back()}>
        Fermer
      </Button>
    </Col>
  );
}
