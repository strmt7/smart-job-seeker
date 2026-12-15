//! Separate present contact facts from a requested residence history.
//! This is an exclusion rule. Never infer an answer from a caption.
use super::{autocomplete_profile_key, FormField};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

#[derive(Default)]
struct Evidence {
    address: bool,
    past: bool,
    history: bool,
    current: bool,
}

impl Evidence {
    fn read(label: &str) -> Self {
        // Canonicalize only the evidence used for comparison. Leave the
        // displayed label and the profile (including leading zeros) intact.
        let text: String = label
            .nfkd()
            .filter(|c| !is_combining_mark(*c))
            .flat_map(char::to_lowercase)
            .collect();
        let mut result = Self::default();
        for word in text
            .split(|c: char| !c.is_alphabetic())
            .filter(|w| !w.is_empty())
        {
            match word {
                "prior"
                | "previous"
                | "previously"
                | "former"
                | "formerly"
                | "past"
                | "ancien"
                | "ancienne"
                | "anciennes"
                | "precedent"
                | "precedente"
                | "precedentes"
                | "anterieur"
                | "anterieure"
                | "anterieures"
                | "anterior"
                | "anteriores"
                | "precedenti"
                | "antigo"
                | "antiga"
                | "fruhere"
                | "fruherer"
                | "fruheren"
                | "vorherige"
                | "vorheriger"
                | "vorherigen"
                | "ehemalige"
                | "ehemaliger"
                | "bisherige"
                | "bisheriger"
                | "letzte"
                | "letzter"
                | "προηγουμενη"
                | "προηγουμενο"
                | "προηγουμενησ"
                | "προηγουμενης"
                | "προηγουμενεσ"
                | "προηγουμενες" => result.past = true,
                "current" | "currently" | "present" | "now" | "actuel" | "actuelle" | "actual"
                | "atual" | "attuale" | "aktuelle" | "aktueller" | "jetzige" | "derzeitige"
                | "τρεχουσα" | "σημερινη" => result.current = true,
                "history" | "historique" | "historial" | "historico" | "storico" | "ιστορικο" => {
                    result.history = true
                }
                "wohnsitzverlauf" | "adresshistorie" => {
                    result.history = true;
                    result.address = true;
                }
                "address"
                | "addresses"
                | "residence"
                | "residences"
                | "residential"
                | "housing"
                | "reside"
                | "resided"
                | "lived"
                | "home"
                | "city"
                | "town"
                | "postcode"
                | "postal"
                | "zip"
                | "country"
                | "street"
                | "adresse"
                | "adresses"
                | "domicile"
                | "ville"
                | "pays"
                | "direccion"
                | "direcciones"
                | "domicilio"
                | "domicilios"
                | "ciudad"
                | "localidad"
                | "endereco"
                | "morada"
                | "cidade"
                | "pais"
                | "indirizzo"
                | "residenza"
                | "citta"
                | "wohnadresse"
                | "wohnort"
                | "wohnsitz"
                | "anschrift"
                | "stadt"
                | "postleitzahl"
                | "plz"
                | "διευθυνση"
                | "κατοικια"
                | "πολη"
                | "ταχυδρομικοσ"
                | "ταχυδρομικος"
                | "χωρα" => result.address = true,
                _ => {}
            }
        }
        result
    }
}

pub(super) fn address_key(key: &str) -> bool {
    matches!(
        key,
        "address"
            | "address_line1"
            | "address_line2"
            | "address_line3"
            | "postal_code"
            | "city"
            | "region"
            | "country"
    )
}

/// A history collection may contain the current home. Only an explicit,
/// narrower current scope can disambiguate it. A conflicting former address
/// is always withheld, even if a nested caption or site hint says current.
pub(super) fn historical_address(field: &FormField) -> bool {
    let mut address = autocomplete_profile_key(field).is_some_and(address_key);
    let mut past = false;
    let mut history = false;
    let chain = field
        .context
        .sections
        .iter()
        .map(|s| (s.label.as_str(), !s.inferred))
        .chain(std::iter::once((field.label.as_str(), true)));
    for (label, explicit) in chain {
        let evidence = Evidence::read(label);
        address |= evidence.address;
        past |= evidence.past;
        if evidence.history && evidence.address {
            history = true;
        } else if explicit && evidence.current && address {
            history = false;
        }
    }
    address && (past || history)
}
