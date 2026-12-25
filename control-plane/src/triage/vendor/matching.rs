//! The one rule engine (architecture.md "Vendor VEX"): which software and packages a vendor's product is,
//! and which claim is current for a place. Pure functions on exact identifiers.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, HashMap},
};

use armoury_httpapi::models::VexMatchRule as Rule;
use uuid::Uuid;

use super::{
    super::vex::product::{self, Algorithm, Artifact},
    Error, Identity, Product,
    purl::Purl,
};

/// A piece of software in scope, by what a vendor can name it.
#[derive(Clone, Debug)]
pub struct Software {
    pub id: Uuid,
    /// The SHA-256 digest of an image or another OCI artifact, in hex.
    digest: Option<String>,
    purl: Purl,
}

impl TryFrom<Artifact> for Software {
    type Error = Error;

    fn try_from(artifact: Artifact) -> Result<Self, Error> {
        let software = product::Software::try_from(artifact)?;
        let purl = Purl::parse(&software.purl).ok_or(Error::Software(software.id))?;
        let digest = software.artifact_type != "package" && software.algorithm == Algorithm::Sha256;
        Ok(Self {
            id: software.id,
            digest: digest.then_some(software.hash),
            purl,
        })
    }
}

impl Identity {
    /// The rule by which the vendor's purls name `actual`.
    fn names(&self, actual: &Purl) -> Option<Rule> {
        let by = |versioned: bool| {
            self.purls
                .iter()
                .any(|purl| purl.has_version() == versioned && purl.names(actual))
        };
        if by(true) {
            Some(Rule::PurlWithVersion)
        } else if !self.hashed && !self.purls.iter().any(Purl::has_version) && by(false) {
            // A digest, a hash or another purl with a version is of one build, never of every version.
            Some(Rule::PurlWithoutVersion)
        } else {
            None
        }
    }

    fn is(&self, software: &Software) -> Option<Rule> {
        let same = software
            .digest
            .as_ref()
            .is_some_and(|digest| self.digests.contains(digest));
        if same {
            return Some(Rule::ImageDigest);
        }
        self.names(&software.purl)
    }
}

impl Product {
    /// The rule by which a claim about this product covers a finding of `packages` in `software`.
    pub fn covers(&self, software: &Software, packages: &[Purl]) -> Option<Rule> {
        let product = self.identity.is(software);
        let part = self.part.as_ref().map(|(_, part)| part);
        let named = part.unwrap_or(&self.identity);
        let package = packages.iter().filter_map(|purl| named.names(purl)).min();
        match part {
            Some(_) => product.filter(|_| package.is_some()),
            None => product.into_iter().chain(package).min(),
        }
    }
}

/// The software in scope and the packages in it that some products can be.
#[derive(Default)]
pub struct Fleet {
    software: Vec<Software>,
    by_digest: HashMap<String, Vec<usize>>,
    by_base: HashMap<String, Vec<usize>>,
    /// By the base of its purl: each package and the software that has it.
    packages: HashMap<String, Vec<(Purl, Vec<Uuid>)>>,
}

impl Fleet {
    pub fn new(software: Vec<Software>, packages: Vec<(String, Vec<Uuid>)>) -> Self {
        let mut fleet = Self::default();
        for (at, one) in software.iter().enumerate() {
            if let Some(digest) = &one.digest {
                fleet.by_digest.entry(digest.clone()).or_default().push(at);
            }
            fleet.by_base.entry(one.purl.base()).or_default().push(at);
        }
        fleet.software = software;
        for (text, holders) in packages {
            if let Some(purl) = Purl::parse(&text) {
                let same = fleet.packages.entry(purl.base()).or_default();
                same.push((purl, holders));
            }
        }
        fleet
    }

    /// The software that a statement about `products` matches, each under its most specific rule.
    pub fn matches<'a>(&self, products: impl Iterator<Item = &'a Product>) -> BTreeMap<Uuid, Rule> {
        let mut found = BTreeMap::new();
        let mut add = |software: Uuid, rule: Rule| {
            let known = found.entry(software).or_insert(rule);
            *known = rule.min(*known);
        };
        for product in products {
            let identity = &product.identity;
            let digests = identity.digests.iter().map(|key| self.by_digest.get(key));
            let bases = identity.purls.iter().map(|purl| purl.base());
            let named = bases.clone().map(|base| self.by_base.get(&base));
            for at in digests.chain(named).flatten().flatten() {
                if let Some(software) = self.software.get(*at)
                    && let Some(rule) = identity.is(software)
                {
                    add(software.id, rule);
                }
            }
            if product.part.is_some() {
                continue;
            }
            for (purl, holders) in bases.filter_map(|base| self.packages.get(&base)).flatten() {
                if let Some(rule) = identity.names(purl) {
                    holders.iter().for_each(|holder| add(*holder, rule));
                }
            }
        }
        found
    }
}

/// One finding of one package version in one piece of software, with the purl of each copy.
#[derive(Debug)]
pub struct Place {
    pub software: Software,
    pub packages: Vec<Purl>,
}

/// A statement that names the vulnerability of a finding.
#[derive(Debug)]
pub struct Candidate {
    pub vendor: String,
    /// Which of two statements is current: the later time, then the later import.
    pub stated_us: i64,
    pub entry_seq: i64,
    /// Its place in the document; the last word of a document that says two things at one time.
    pub position: i32,
    pub products: Vec<Product>,
}

/// The current claim of each vendor for each place, as the index of its statement, its rule and its
/// number of places.
pub fn current(candidates: &[Candidate], places: &[Place]) -> BTreeMap<(usize, Rule), i64> {
    let mut claims = BTreeMap::new();
    for place in places {
        let mut latest: BTreeMap<&str, _> = BTreeMap::new();
        for (at, candidate) in candidates.iter().enumerate() {
            let covering = candidate
                .products
                .iter()
                .filter_map(|product| product.covers(&place.software, &place.packages));
            let Some(rule) = covering.min() else { continue };
            let time = (candidate.stated_us, candidate.entry_seq);
            let order = (time, Reverse(rule), candidate.position);
            let known = latest.entry(&candidate.vendor).or_insert((order, at, rule));
            if order > known.0 {
                *known = (order, at, rule);
            }
        }
        for (_, at, rule) in latest.into_values() {
            *claims.entry((at, rule)).or_insert(0) += 1;
        }
    }
    claims
}
