//! Compare country evidence without silently replacing either source.
use crate::{Boundaries, Error};

/// How the provider label relates to the IDs returned at the supplied point.
/// Agreement is not a measurement of the accuracy of the original IP fix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CountryStatus {
    /// No country was supplied for comparison.
    NoProvider,
    /// The provider ID is absent from the referenced geometry of this pack.
    OutsideCoverage,
    /// The provider has geometry elsewhere but the point has no matches.
    NoLandMatch,
    /// The exact provider ID occurs among the returned IDs.
    Agreement,
    /// The sources differ in a region requiring an explicit administrative view.
    PolicyReview,
    /// The provider is represented elsewhere but does not match here.
    Conflict,
}
impl CountryStatus {
    /// Stable spelling used by the optional offline audit interchange.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NoProvider => "no_provider",
            Self::OutsideCoverage => "outside_coverage",
            Self::NoLandMatch => "no_land_match",
            Self::Agreement => "agreement",
            Self::PolicyReview => "policy_review",
            Self::Conflict => "conflict",
        }
    }
}

/// Which country evidence the application explicitly wants to use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountryPolicy {
    /// Require an exact match and one unambiguous country-level ID.
    RequireAgreement,
    /// Use the original provider code even if the coordinate is outside coverage.
    Provider,
    /// Use geometry only when exactly one two-letter country ID is present.
    Boundary,
}

/// Both original sources. Subdivision prefixes never imply a country.
#[derive(Debug, PartialEq, Eq)]
pub struct CountryEvidence<'a> {
    /// Original optional provider code.
    pub provider: Option<&'a str>,
    /// All matching pack IDs, including subdivisions and overlaps.
    pub ids: Vec<&'a str>,
    /// Comparison before applying a caller policy.
    pub status: CountryStatus,
}
impl<'a> CountryEvidence<'a> {
    /// Resolve only according to the requested policy. Ambiguous geometry
    /// stays unresolved. Custom packs must use uppercase two-letter country IDs.
    pub fn select(&self, policy: CountryPolicy) -> Option<&'a str> {
        if policy == CountryPolicy::Provider {
            return self.provider;
        }
        if policy == CountryPolicy::RequireAgreement && self.status != CountryStatus::Agreement {
            return None;
        }
        let mut countries = self
            .ids
            .iter()
            .copied()
            .filter(|id| id.len() == 2 && id.bytes().all(|c| c.is_ascii_uppercase()));
        let first = countries.next()?;
        if countries.any(|other| other != first) {
            return None;
        }
        if policy == CountryPolicy::RequireAgreement && self.provider != Some(first) {
            return None;
        }
        Some(first)
    }
}

// Review hints only. Never alias competing codes or infer sovereignty.
fn policy_review(cc: &str, ids: &[&str]) -> bool {
    if matches!(cc, "UA" | "RU")
        && !ids
            .iter()
            .any(|id| matches!(*id, "UA-40" | "UA-43" | "RU-CR" | "RU-SEV"))
    {
        return false;
    }
    ids.iter().any(|&id| {
        matches!(
            (cc, id),
            ("IL", "PS")
                | ("PS", "IL")
                | ("EH", "MA")
                | ("MA", "EH")
                | ("RS", "XK")
                | ("XK", "RS")
                | ("TW", "CN")
                | ("CN", "TW")
                | ("UA", "RU")
                | ("RU", "UA")
                | ("VN", "CN-HI")
        )
    })
}

/// The original approximate IP fix, including its source, precision and
/// optional clock, alongside independent geographic evidence.
#[cfg(feature = "geoip")]
#[derive(Debug)]
pub struct GeoIpEvidence<'a> {
    /// Unmodified provider record. A supplied clock may itself derive from the point.
    pub record: &'a rs_geoip::GeoFixWithZone,
    /// Comparison and explicit country selection.
    pub country: CountryEvidence<'a>,
}

impl Boundaries {
    /// Compare an IP record without discarding its source, accuracy kind or clock.
    #[cfg(feature = "geoip")]
    pub fn assess_record<'a>(
        &'a self,
        record: &'a rs_geoip::GeoFixWithZone,
    ) -> Result<GeoIpEvidence<'a>, Error> {
        Ok(GeoIpEvidence {
            record,
            country: self.assess_fix(&record.fix)?,
        })
    }

    /// Compare a provider country with all IDs at a point. A missing match
    /// never snaps to another point. Policy hints are conservative and
    /// non-exhaustive. Applications can inspect all IDs for their own rules.
    pub fn assess<'a>(
        &'a self,
        lat: f64,
        lon: f64,
        provider: Option<&'a str>,
    ) -> Result<CountryEvidence<'a>, Error> {
        let ids: Vec<_> = self.ids(lat, lon)?.collect();
        let provider = provider.filter(|s| !s.is_empty());
        let status = match provider {
            None => CountryStatus::NoProvider,
            Some(cc) if ids.contains(&cc) => CountryStatus::Agreement,
            Some(cc) if policy_review(cc, &ids) => CountryStatus::PolicyReview,
            Some(cc) if !self.references(cc) => CountryStatus::OutsideCoverage,
            Some(_) if ids.is_empty() => CountryStatus::NoLandMatch,
            Some(_) => CountryStatus::Conflict,
        };
        Ok(CountryEvidence {
            provider,
            ids,
            status,
        })
    }

    /// Compare a borrowed GeoIP record. The caller retains its original
    /// coordinates, source, accuracy kind, city and time zone.
    #[cfg(feature = "geoip")]
    pub fn assess_fix<'a>(
        &'a self,
        fix: &'a rs_geoip::GeoFix,
    ) -> Result<CountryEvidence<'a>, Error> {
        self.assess(
            fix.point.latitude,
            fix.point.longitude,
            fix.country_code.as_deref(),
        )
    }
}

#[test]
fn overlapping_countries_need_an_explicit_choice() {
    let e = CountryEvidence {
        provider: Some("FR"),
        ids: vec!["MF", "FR"],
        status: CountryStatus::Agreement,
    };
    assert_eq!(e.select(CountryPolicy::RequireAgreement), None);
    assert_eq!(e.select(CountryPolicy::Boundary), None);
    assert_eq!(e.select(CountryPolicy::Provider), Some("FR"));
}
