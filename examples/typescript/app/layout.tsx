import { Col, Text, type Child } from "@naflow/ui";

// Cadre commun à tous les écrans (comme app/layout.tsx de Next.js).
export default function Layout({ children }: { children?: Child }) {
  return (
    <Col fill padding={24} gap={20} bg="#FBFAF8">
      <Text size={26} bold color="#1B1B1A">
        Naflow en TypeScript
      </Text>
      {children}
    </Col>
  );
}
