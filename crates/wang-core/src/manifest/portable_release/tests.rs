use super::*;

const SITE: &str = "https://example.invalid/team/repo";
const TAG: &str = "refs/tags/libs/math/v1.2.3";
const TREE: [u8; 32] = [0x31; 32];
// Independently written digest over the documented bounded transcript,
// deliberately not calculated from the supplied claims in this test.
const APPROVED: &str = "0c040ad0e08b98b4026000910b793062f163f32d6d4173d14b85a3d0a57415d6";

fn pinned() -> [u8; 32] { hex::decode(APPROVED).unwrap().try_into().unwrap() }

fn route(site: &str, subdir: &str, name: &str, version: &str) -> GitModuleRoute {
    GitModuleRoute::new(PortableHttpsOrigin::parse(site).unwrap(), subdir, name, version).unwrap()
}

fn claims(route: GitModuleRoute, raw: &str, commit: &str, tree: [u8; 32]) -> GitReleaseClaims {
    let tag = route.stable_ref();
    GitReleaseClaims::new(route, &tag, raw, commit, tree).unwrap()
}

fn sample() -> GitReleaseClaims {
    claims(route(SITE, "libs/math", "math", "1.2.3"), &"a".repeat(40), &"b".repeat(40), TREE)
}

fn approved() -> ApprovedGitRelease {
    sample().admit(&IndependentReleasePin::from_fixture(
        route(SITE, "libs/math", "math", "1.2.3"), pinned(),
    ).unwrap()).unwrap()
}

#[test]
fn portable_git_claim_rejects_path_aliases_and_nonexact_ref_shapes() {
    for origin in [
        "file:///C:/some/export", "ssh://example.invalid/team/repo",
        "https://user@example.invalid/team/repo", "https://example.invalid:443/team/repo",
        "https://Example.invalid/team/repo", "https://example.invalid/team/../repo",
        "https://example.invalid/team/repo.git", "https://example.invalid/team/repo?key=x",
        "https://example.invalid/team/repo#section", "https://example.invalid/team/%72epo",
        "https://example.invalid/team/repo/", "https://example.invalid/alias//repo",
        "https://127.0.0.1/team/repo", "https://127.0x1/team/repo",
        "https://example.1invalid/team/repo",
    ] {
        assert_eq!(PortableHttpsOrigin::parse(origin), Err(Refusal::Origin));
    }
    for subdir in ["../shared", "libs\\math", "lib/CON", "libs/math/"] {
        assert_eq!(GitModuleRoute::new(PortableHttpsOrigin::parse(SITE).unwrap(), subdir, "math", "1.2.3"),
            Err(Refusal::Route));
    }
    for version in ["1.2", "01.2.3", "^1.2.3", "1.2.3-alpha", "18446744073709551616.2.3"] {
        assert_eq!(GitModuleRoute::new(PortableHttpsOrigin::parse(SITE).unwrap(), "", "math", version),
            Err(Refusal::Route));
    }
    let root = route(SITE, "", "math", "1.2.3");
    assert!(GitReleaseClaims::new(root.clone(), "refs/tags/v1.2.3", &"d".repeat(64), &"d".repeat(64), TREE).is_ok());
    for (reference, raw, commit) in [
        (TAG, "a".repeat(40), "b".repeat(40)),
        ("refs/heads/v1.2.3", "a".repeat(40), "b".repeat(40)),
        ("refs/tags/v1.2.3", "a".repeat(64), "b".repeat(40)),
        ("refs/tags/v1.2.3", "A".repeat(40), "b".repeat(40)),
        ("refs/tags/v1.2.3", "0".repeat(40), "b".repeat(40)),
    ] {
        assert!(matches!(GitReleaseClaims::new(root.clone(), reference, &raw, &commit, TREE), Err(Refusal::GitIdentity)));
    }
}

#[test]
fn independent_provenance_pin_binds_origin_selector_and_content_without_activation() {
    let allowed = route(SITE, "libs/math", "math", "1.2.3");
    let approval = IndependentReleasePin::from_fixture(allowed.clone(), pinned()).unwrap();
    let release = sample().admit(&approval).unwrap();
    let pin = release.pin();
    assert_eq!(pin.route().origin().as_str(), SITE);
    assert_eq!((pin.route().subdir(), pin.route().module(), pin.route().version()), ("libs/math", "math", "1.2.3"));
    assert_eq!(pin.full_ref(), TAG);
    assert_eq!(pin.raw_tag(), "a".repeat(40).as_str());
    assert_eq!(pin.commit(), "b".repeat(40).as_str());
    assert_eq!(pin.content_digest(), &TREE);
    assert_eq!(pin.release_sha256(), &pinned());
    for changed in [
        claims(route("https://mirror.invalid/team/repo", "libs/math", "math", "1.2.3"), &"a".repeat(40), &"b".repeat(40), TREE),
        claims(route(SITE, "libs/copy", "math", "1.2.3"), &"a".repeat(40), &"b".repeat(40), TREE),
        claims(route(SITE, "libs/math", "copy", "1.2.3"), &"a".repeat(40), &"b".repeat(40), TREE),
        claims(route(SITE, "libs/math", "math", "1.2.4"), &"a".repeat(40), &"b".repeat(40), TREE),
        claims(allowed.clone(), &"c".repeat(40), &"b".repeat(40), TREE),
        claims(allowed.clone(), &"a".repeat(40), &"c".repeat(40), TREE),
        claims(allowed.clone(), &"a".repeat(40), &"b".repeat(40), [0x32; 32]),
    ] {
        assert!(matches!(changed.admit(&approval), Err(Refusal::Approval)));
    }
    let tree_only = IndependentReleasePin::from_fixture(allowed, TREE).unwrap();
    assert!(matches!(sample().admit(&tree_only), Err(Refusal::Approval)));
}

#[test]
fn enable_intent_is_per_project_and_stale_lock_or_policy_refuses() {
    let admitted = approved();
    let allowed = admitted.pin().route();
    let manifest = b"[modules]\nallow=['mathlib']\n";
    let other_manifest = b"[modules]\nallow=[]\n";
    let old_lock = b"existing exact lock bytes\n";
    let request = |alias, exact_route, exact_release_sha256| ExplicitProjectEnable {
        alias, exact_route, exact_release_sha256,
    };
    let plan = ProjectBindingPlan::prepare(
        ProjectLockSnapshot::capture(manifest, Some(old_lock)).unwrap(),
        request("mathlib", allowed, admitted.pin().release_sha256()), &admitted,
    ).unwrap();
    assert_eq!(plan.alias(), "mathlib");
    assert_eq!(plan.pin().content_digest(), &TREE);
    assert_eq!(plan.verify_current(manifest, Some(old_lock)), Ok(()));
    assert_eq!(plan.verify_current(other_manifest, Some(old_lock)), Err(Refusal::StaleProject));
    assert_eq!(plan.verify_current(manifest, Some(b"existing exact lock bytes\r\n")), Err(Refusal::StaleProject));
    assert_eq!(plan.verify_current(manifest, None), Err(Refusal::StaleProject));
    let other = ProjectBindingPlan::prepare(
        ProjectLockSnapshot::capture(other_manifest, None).unwrap(),
        request("numbers", allowed, admitted.pin().release_sha256()), &admitted,
    ).unwrap();
    assert_eq!(other.alias(), "numbers");
    assert_eq!(other.pin(), plan.pin());
    assert_eq!(other.verify_current(other_manifest, Some(b"")), Err(Refusal::StaleProject));
    assert_eq!(other.verify_current(other_manifest, None), Ok(()));
    for alias in ["fs", "minstd", "../math", "math-old"] {
        assert!(matches!(ProjectBindingPlan::prepare(
            ProjectLockSnapshot::capture(manifest, Some(old_lock)).unwrap(),
            request(alias, allowed, admitted.pin().release_sha256()), &admitted,
        ), Err(Refusal::Alias)));
    }
    assert!(matches!(ProjectBindingPlan::prepare(
        ProjectLockSnapshot::capture(manifest, Some(old_lock)).unwrap(),
        request("mathlib", allowed, &[0x31; 32]), &admitted,
    ), Err(Refusal::Approval)));
}
