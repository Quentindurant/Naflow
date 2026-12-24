//! Suivi d'une demande de permission par le focus de la fenêtre de l'app (ADR 0015) : la
//! fenêtre du système le prend en s'affichant et le rend en se refermant.
//!
//! Sans JNI ni horloge, pour être testé sur le poste : `focus` lit le focus et `attendre`
//! patiente un pas. Le temps est compté en pas, donc les tests sont exacts et instantanés.

use std::time::Duration;

/// Comment la demande s'est terminée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fin {
    /// La fenêtre du système s'est affichée puis refermée : l'utilisateur a répondu.
    Repondu,
    /// Aucune fenêtre dans le délai d'apparition. Android a pu répondre sans rien afficher
    /// (refus définitif), ou la fenêtre est très lente : rien n'est conclu.
    SansFenetre,
    /// La fenêtre est restée affichée au-delà du délai de réponse.
    SansReponse,
}

/// Les délais du suivi.
#[derive(Debug, Clone, Copy)]
pub struct Delais {
    /// Temps laissé à la fenêtre du système pour apparaître. Large : sur un téléphone lent
    /// ou chargé, elle peut mettre plusieurs secondes.
    pub apparition: Duration,
    /// Temps laissé à l'utilisateur pour répondre.
    pub reponse: Duration,
    /// Intervalle entre deux lectures du focus.
    pub pas: Duration,
}

impl Delais {
    /// Pour une permission déjà refusée (B-098c) : si Android ne montre rien en 3 s, c'est
    /// le refus définitif connu, inutile d'attendre davantage.
    pub fn deja_refusee() -> Self {
        Delais { apparition: Duration::from_secs(3), ..Delais::default() }
    }
}

impl Default for Delais {
    fn default() -> Self {
        Delais {
            apparition: Duration::from_secs(10),
            reponse: Duration::from_secs(600),
            pas: Duration::from_millis(100),
        }
    }
}

/// Suit la demande jusqu'à sa fin. Une fenêtre qui prend le focus tard, mais dans le délai
/// d'apparition, est suivie jusqu'à la réponse.
pub fn suivre<E>(
    delais: Delais,
    mut focus: impl FnMut() -> Result<bool, E>,
    mut attendre: impl FnMut(Duration),
) -> Result<Fin, E> {
    let pas = delais.pas.max(Duration::from_millis(1));
    let pas_max = |limite: Duration| (limite.as_millis() / pas.as_millis()).max(1);
    // 1. La fenêtre du système apparaît : l'app perd le focus.
    let mut perdu = false;
    for _ in 0..pas_max(delais.apparition) {
        if !focus()? {
            perdu = true;
            break;
        }
        attendre(pas);
    }
    if !perdu {
        return Ok(Fin::SansFenetre);
    }
    // 2. Elle se referme : l'app retrouve le focus.
    for _ in 0..pas_max(delais.reponse) {
        if focus()? {
            return Ok(Fin::Repondu);
        }
        attendre(pas);
    }
    Ok(Fin::SansReponse)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Simule le focus de l'app : perdu de `perte` à `retour` (en millisecondes depuis la
    /// demande) ; renvoie la fin et le temps écoulé.
    fn simuler(perte: Option<u64>, retour: Option<u64>) -> (Fin, u64) {
        let temps = std::cell::Cell::new(0u64);
        let fin = suivre::<()>(
            Delais::default(),
            || {
                let t = temps.get();
                let sans_focus = perte.is_some_and(|p| t >= p) && retour.is_none_or(|r| t < r);
                Ok(!sans_focus)
            },
            |d| temps.set(temps.get() + d.as_millis() as u64),
        )
        .unwrap();
        (fin, temps.get())
    }

    #[test]
    fn fenetre_rapide_puis_reponse() {
        assert_eq!(simuler(Some(300), Some(2_000)), (Fin::Repondu, 2_000));
    }

    #[test]
    fn telephone_lent_la_fenetre_apparait_apres_3_s() {
        // Le cas signalé : avant B-098d, le suivi concluait au refus définitif après 3 s.
        assert_eq!(simuler(Some(4_500), Some(9_000)), (Fin::Repondu, 9_000));
        assert_eq!(simuler(Some(9_900), Some(12_000)).0, Fin::Repondu);
    }

    #[test]
    fn aucune_fenetre_rien_n_est_conclu() {
        assert_eq!(simuler(None, None), (Fin::SansFenetre, 10_000));
    }

    #[test]
    fn deja_refusee_on_conclut_vite() {
        let temps = std::cell::Cell::new(0u64);
        let fin = suivre::<()>(Delais::deja_refusee(), || Ok(true), |d| temps.set(temps.get() + d.as_millis() as u64));
        assert_eq!((fin, temps.get()), (Ok(Fin::SansFenetre), 3_000));
    }

    #[test]
    fn fenetre_laissee_ouverte() {
        assert_eq!(simuler(Some(500), None).0, Fin::SansReponse);
    }

    #[test]
    fn une_erreur_de_lecture_arrete_le_suivi() {
        assert_eq!(suivre(Delais::default(), || Err("jni"), |_| {}), Err("jni"));
    }
}
