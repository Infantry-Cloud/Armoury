//! The rules on places and the fleet: their order, what a claim covers, and which claim is current.

use std::collections::BTreeMap;

use armoury_httpapi::models::VexMatchRule::{
    self as Rule, ImageDigest, PurlWithVersion, PurlWithoutVersion,
};
use uuid::Uuid;

use super::super::{
    Identity, Product,
    matching::{Candidate, Fleet, Place, Software, current},
    purl::Purl,
};
use crate::triage::vex::product::Artifact;

const LIB: &str = "pkg:npm/lib@1.0.0";

fn hex(n: u8) -> String {
    format!("{n:02x}").repeat(32)
}

fn artifact(n: u8) -> Artifact {
    Artifact {
        artifact_id: Uuid::from_u128(u128::from(n)),
        artifact_type: "image".to_owned(),
        repository: "acme/app".to_owned(),
        digest: format!("sha256:{}", hex(n)),
        ecosystem: None,
        version: None,
        url: "https://ghcr.io".to_owned(),
    }
}

fn image(n: u8) -> Software {
    artifact(n).try_into().unwrap()
}

/// npm `billing` 2.0.0 of a feed, whose archive has the digest `n`.
fn feed(n: u8) -> Software {
    let version = Artifact {
        artifact_type: "package".to_owned(),
        repository: "billing".to_owned(),
        ecosystem: Some("npm".to_owned()),
        version: Some("2.0.0".to_owned()),
        ..artifact(n)
    };
    version.try_into().unwrap()
}

fn identity(ids: &[&str]) -> Identity {
    Identity::new(ids.iter().copied(), None, false)
}

fn whole(id: &str) -> Product {
    Product {
        name: id.to_owned(),
        identity: identity(&[id]),
        part: None,
    }
}

fn part(id: &str, part: &str) -> Product {
    Product {
        part: Some((part.to_owned(), identity(&[part]))),
        ..whole(id)
    }
}

fn purls(texts: &[&str]) -> Vec<Purl> {
    texts.iter().filter_map(|text| Purl::parse(text)).collect()
}

#[test]
fn a_product_covers_a_finding_by_the_first_rule_that_holds() {
    let by_digest = format!("pkg:oci/app@sha256:{}", hex(1));
    let elsewhere = format!("{by_digest}?repository_url=mirror.example/app");
    let other = format!("pkg:oci/app@sha256:{}", hex(9));
    let repository = "pkg:oci/app?repository_url=ghcr.io/acme/app";
    let link = "urn:cdx:3e671687-395b-41f5-a30f-a58921a69b79/1#lib";
    #[rustfmt::skip]
    let cases: [(&str, Product, Software, Option<Rule>); 26] = [
        ("the image", whole(&by_digest), image(1), Some(ImageDigest)),
        ("the image in another registry", whole(&elsewhere), image(1), Some(ImageDigest)),
        ("an ID that ends in the digest", whole(&format!("ghcr.io/acme/app@sha256:{}", hex(1))), image(1), Some(ImageDigest)),
        ("a Docker purl", whole(&format!("pkg:docker/acme/app@sha256%3A{}?platform=linux", hex(1))), image(1), Some(ImageDigest)),
        ("a Docker purl of another image", whole(&format!("pkg:docker/acme/app@sha256:{}", hex(9))), image(1), None),
        ("a Docker tag", whole("pkg:docker/acme/app@1.0"), image(1), None),
        ("another image", whole(&other), image(1), None),
        ("each image of the repository", whole(repository), image(1), Some(PurlWithoutVersion)),
        ("a repository name alone", whole("pkg:oci/app"), image(1), None),
        ("a tag", whole("pkg:oci/app@1.0?repository_url=ghcr.io/acme/app"), image(1), None),
        ("a tag as a qualifier", whole(&format!("{repository}&tag=1.0")), image(1), None),
        ("the digest of a feed archive", whole(&by_digest), feed(1), None),
        ("a feed version", whole("pkg:npm/billing@2.0.0"), feed(1), Some(PurlWithVersion)),
        ("each feed version", whole("pkg:npm/billing"), feed(1), Some(PurlWithoutVersion)),
        ("another feed version", whole("pkg:npm/billing@2.0.1"), feed(1), None),
        ("the package", whole(LIB), image(1), Some(PurlWithVersion)),
        ("each version of the package", whole("pkg:npm/lib"), image(1), Some(PurlWithoutVersion)),
        ("another package", whole("pkg:npm/other@1.0.0"), image(1), None),
        ("a name", whole("lib 1.0.0"), image(1), None),
        ("a CPE", whole("cpe:2.3:a:acme:lib:1.0.0:*:*:*:*:*:*:*"), image(1), None),
        ("a BOM-Link", whole(link), image(1), None),
        ("the package in the image", part(&by_digest, LIB), image(1), Some(ImageDigest)),
        ("any version of it in the image", part(&by_digest, "pkg:npm/lib"), image(1), Some(ImageDigest)),
        ("another package in the image", part(&by_digest, "pkg:npm/other@1.0.0"), image(1), None),
        ("the package in another image", part(&other, LIB), image(1), None),
        ("the package in the package", part(LIB, LIB), image(1), None),
    ];
    for (what, product, software, rule) in cases {
        assert_eq!(product.covers(&software, &purls(&[LIB])), rule, "{what}");
    }
    // A finding whose package has no purl is only in a claim about its whole software.
    assert_eq!(whole(&by_digest).covers(&image(1), &[]), Some(ImageDigest));
    assert_eq!(part(&by_digest, LIB).covers(&image(1), &[]), None);
}

#[test]
fn a_hash_or_a_version_beside_a_bare_purl_never_covers_every_version() {
    let bare = identity(&["pkg:npm/lib"]);
    let product = |identity| Product {
        name: "lib".to_owned(),
        identity,
        part: None,
    };
    let found = |identity| product(identity).covers(&image(1), &purls(&[LIB]));
    assert_eq!(found(bare.clone()), Some(PurlWithoutVersion));
    let hashed = Identity {
        hashed: true,
        ..bare
    };
    assert_eq!(found(hashed), None);
    assert_eq!(found(identity(&["pkg:npm/lib", "pkg:npm/lib@2.0.0"])), None);
    // A hash that is not comparable leaves the exact version.
    let versioned = Identity::new([LIB].into_iter(), Some("not hex"), true);
    assert_eq!(found(versioned), Some(PurlWithVersion));
}

#[test]
fn the_fleet_match_counts_each_software_under_its_most_specific_rule() {
    let ids = |numbers: &[u128]| numbers.iter().copied().map(Uuid::from_u128).collect();
    let packages = vec![
        (format!("{LIB}?x=1"), ids(&[1, 2])),
        ("pkg:npm/lib@2.0.0".to_owned(), ids(&[3])),
        ("not a purl".to_owned(), ids(&[3])),
    ];
    let fleet = Fleet::new(vec![image(1), image(2), image(3), feed(4)], packages);
    let matched = |products: &[Product]| -> Vec<(u128, Rule)> {
        let found: BTreeMap<Uuid, Rule> = fleet.matches(products.iter());
        found
            .iter()
            .map(|(id, rule)| (id.as_u128(), *rule))
            .collect()
    };
    let digest = format!("pkg:oci/app@sha256:{}", hex(1));
    assert_eq!(matched(&[whole(&digest)]), [(1, ImageDigest)]);
    assert_eq!(
        matched(&[whole(LIB)]),
        [(1, PurlWithVersion), (2, PurlWithVersion)]
    );
    assert_eq!(
        matched(&[whole("pkg:npm/lib"), whole(LIB), whole(&digest)]),
        [
            (1, ImageDigest),
            (2, PurlWithVersion),
            (3, PurlWithoutVersion)
        ]
    );
    assert_eq!(
        matched(&[whole("pkg:npm/billing")]),
        [(4, PurlWithoutVersion)]
    );
    // A component matches in its product only.
    assert_eq!(matched(&[part(&digest, LIB)]), [(1, ImageDigest)]);
    assert_eq!(matched(&[part("pkg:oci/none", LIB)]), []);
    assert_eq!(matched(&[whole("lib")]), []);
    assert_eq!(matched(&[]), []);
}

#[test]
fn the_latest_claim_of_each_vendor_is_current_before_the_more_specific_rule() {
    let said = |vendor: &str, stated_us, entry_seq, position, id: &str| Candidate {
        vendor: vendor.to_owned(),
        stated_us,
        entry_seq,
        position,
        products: vec![whole(id)],
    };
    let places: Vec<Place> = (1..=3)
        .map(|n| Place {
            software: image(n),
            packages: purls(&[LIB]),
        })
        .collect();
    let now = |candidates: &[Candidate]| -> Vec<((usize, Rule), i64)> {
        current(candidates, &places).into_iter().collect()
    };
    let digest = format!("pkg:oci/app@sha256:{}", hex(1));

    // A later bare purl takes the place of an earlier exact digest.
    let later = [
        said("a", 1, 9, 0, &digest),
        said("a", 2, 1, 0, "pkg:npm/lib"),
    ];
    assert_eq!(now(&later), [((1, PurlWithoutVersion), 3)]);
    // An earlier one covers only the places that the later one does not.
    let earlier = [said("a", 2, 1, 0, &digest), said("a", 1, 9, 0, LIB)];
    assert_eq!(
        now(&earlier),
        [((0, ImageDigest), 1), ((1, PurlWithVersion), 2)]
    );
    // At one time: the later import, then the more specific rule, then the last word.
    let imported = [said("a", 1, 2, 0, "pkg:npm/lib"), said("a", 1, 1, 0, LIB)];
    assert_eq!(now(&imported), [((0, PurlWithoutVersion), 3)]);
    let specific = [said("a", 1, 1, 0, LIB), said("a", 1, 1, 1, "pkg:npm/lib")];
    assert_eq!(now(&specific), [((0, PurlWithVersion), 3)]);
    let last = [said("a", 1, 1, 0, LIB), said("a", 1, 1, 1, LIB)];
    assert_eq!(now(&last), [((1, PurlWithVersion), 3)]);
    // Two vendors each have theirs, and a statement about something else has none.
    let two = [
        said("a", 1, 1, 0, LIB),
        said("b", 2, 2, 0, &digest),
        said("c", 3, 3, 0, "pkg:npm/other"),
    ];
    assert_eq!(
        now(&two),
        [((0, PurlWithVersion), 3), ((1, ImageDigest), 1)]
    );
}
