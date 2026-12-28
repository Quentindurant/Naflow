"use client";
import { useCallback, useEffect, useMemo, useState } from "react";

export default function Panier({ remise = 1 }: { remise?: number }) {
  const [n, setN] = useState(1);
  const [autre, setAutre] = useState(0);
  const [journal, setJournal] = useState("");
  const [nettoyages, setNettoyages] = useState(0);
  const total = useMemo(() => n * 3 - remise, [n, remise]);
  const plus = useCallback(() => setN((v) => v + 1), []);
  useEffect(() => {
    setJournal(`effet pour n = ${n}, autre = ${autre}`);
    return () => setNettoyages((c) => c + 1);
  }, [n]);
  return (
    <main>
      <p>Total : {total}</p>
      <p>{total > 5 ? "cher" : "bon marché"}</p>
      <p>{journal}</p>
      <p>Nettoyages : {nettoyages}</p>
      <button onClick={plus}>Plus</button>
      <button onClick={() => setAutre((a) => a + 1)}>Autre</button>
    </main>
  );
}
