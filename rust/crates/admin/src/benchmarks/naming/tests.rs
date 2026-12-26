//! The name a folder's scores are looked up by, step by step. The models are made up; the excepted ones are read off the table itself.

use super::*;

fn packed(base: &str) -> CardBase {
    CardBase::Packed(base.to_string())
}

/// Made out of `bases`.
fn changed(bases: &[&str]) -> CardBase {
    CardBase::Changed(bases.iter().map(|base| base.to_lowercase()).collect())
}

fn cards(said: &[(&str, CardBase)]) -> HashMap<String, CardBase> {
    said.iter().map(|(repo, card)| ((*repo).to_string(), card.clone())).collect()
}

/// The way to the name of a folder whose files came from `repos`; its own name is the first one's.
fn way(said: &[(&str, CardBase)], repos: &[&str]) -> Way {
    let (memory, cards) = (BenchMemory::new().unwrap(), cards(said));
    let folder = repos[0].rsplit('/').next().unwrap();
    let repos: Vec<String> = repos.iter().map(|repo| (*repo).to_string()).collect();
    Naming { memory: &memory, cards: &cards }.of_folder(folder, &repos)
}

fn name(said: &[(&str, CardBase)], repos: &[&str]) -> BenchName {
    way(said, repos).name
}

/// The name read off the repository `base`.
fn of(slug: &str, base: &str) -> BenchName {
    BenchName::Of { slug: slug.to_string(), base: Some(base.to_string()) }
}

/// The folder's own name.
fn own(slug: &str) -> BenchName {
    BenchName::Of { slug: slug.to_string(), base: None }
}

#[test]
fn a_copy_of_a_copy_bears_the_name_of_the_model_two_steps_away_and_a_third_step_is_not_taken() {
    let chain = [
        ("second/Otter-7B-i1-GGUF", packed("first/Otter-7B-GGUF")),
        ("first/Otter-7B-GGUF", packed("acme/Otter-7B-FP8")),
        ("acme/Otter-7B-FP8", packed("acme/Otter-7B")),
    ];
    assert_eq!(name(&chain[1..], &["first/Otter-7B-GGUF"]), of("otter-7b", "acme/Otter-7B"));
    let two = way(&chain, &["second/Otter-7B-i1-GGUF"]);
    assert_eq!(two.name, of("otter-7b-fp8", "acme/Otter-7B-FP8"), "two steps, and no third");
    let all = ["second/Otter-7B-i1-GGUF", "first/Otter-7B-GGUF", "acme/Otter-7B-FP8"];
    assert_eq!(two.cards, all, "the card at the end is asked for too, and the one it names is not");
    assert_eq!(
        name(&[("a/Otter-GGUF", packed("a/Otter-GGUF"))], &["a/Otter-GGUF"]),
        of("otter", "a/Otter-GGUF"),
        "round and out"
    );
}

#[test]
fn the_table_names_its_repositories_and_the_copies_of_them() {
    for (repo, slug) in Naming::EXCEPTIONS {
        let wanted = slug.map_or(BenchName::Nobodys, |slug| of(slug, repo));
        let base = ("acme/Whale-9B", CardBase::Unsaid);
        // Its own card would name another model: it is not even asked for.
        let itself = way(&[(repo, packed("acme/Whale-9B")), base.clone()], &[repo]);
        assert_eq!((itself.name, itself.cards), (wanted.clone(), Vec::new()), "{repo}");
        let copy = [("one/Copy-GGUF", packed(repo)), (repo, packed("acme/Whale-9B")), base.clone()];
        assert_eq!(name(&copy, &["one/Copy-GGUF"]), wanted, "a copy of {repo}");
        let copy_of_copy = [("two/Copy-GGUF", packed("one/Copy")), ("one/Copy", packed(&repo.to_uppercase()))];
        let named = name(&copy_of_copy, &["two/Copy-GGUF"]);
        assert_eq!(named.slug(), slug, "a copy of a copy of {repo}, its capitals another's");
    }
    let slugs: Vec<&str> = Naming::EXCEPTIONS.iter().filter_map(|(_, slug)| *slug).collect();
    let memory = BenchMemory::new().unwrap();
    assert_eq!(slugs.len(), 4);
    assert!(slugs.iter().all(|slug| memory.page_slug(slug) == *slug), "a name of the table is written as the sources' own are");
}

#[test]
fn a_word_of_a_changed_model_takes_the_name_away_at_every_step() {
    let words = ["Uncensored", "abliterated", "HERETIC", "Looped", "varloop", "Loop4", "loop12"];
    for word in words {
        let changed = format!("maker/Otter-7B-{word}");
        assert_eq!(way(&[], &[&changed]), Way { name: BenchName::Nobodys, cards: Vec::new() }, "{word}: no card is asked for");
        assert_eq!(
            name(&[(&changed, packed("acme/Otter-7B"))], &[&changed]),
            BenchName::Nobodys,
            "{word}: whatever its card says"
        );
        assert_eq!(name(&[("a/Copy-GGUF", packed(&changed))], &["a/Copy-GGUF"]), BenchName::Nobodys, "{word}: a copy of it");
        let far = [("b/Copy-GGUF", packed("a/Copy")), ("a/Copy", packed(&changed))];
        assert_eq!(name(&far, &["b/Copy-GGUF"]), BenchName::Nobodys, "{word}: a copy of a copy of it");
    }
    for word in ["Loop", "loopback", "Censored"] {
        let plain = format!("maker/Otter-7B-{word}");
        assert_ne!(name(&[], &[&plain]), BenchName::Nobodys, "negative: {word} says nothing of a change");
    }
    for author in ["heretic-labs", "Uncensored", "loop9"] {
        let repo = format!("{author}/Otter-7B-GGUF");
        assert_eq!(name(&[], &[&repo]), own("otter-7b"), "negative: {author} is the author's name, and not the model's");
        let copy = [("a/Copy-GGUF", packed(&repo))];
        assert_eq!(name(&copy, &["a/Copy-GGUF"]), of("otter-7b", &repo), "negative: a copy of what {author} made");
    }
}

#[test]
fn a_model_changed_out_of_another_bears_no_scores_and_its_copies_bear_its_own() {
    for bases in [&["acme/Otter-7B"][..], &["acme/Heron-9B"], &["tuner/Otter-7B-Base"], &[]] {
        assert_eq!(name(&[("tuner/Otter-7B", changed(bases))], &["tuner/Otter-7B"]), BenchName::Nobodys, "made out of {bases:?}");
    }
    let copy =
        [("packer/Heron-GGUF", packed("acme/Heron-9B")), ("acme/Heron-9B", changed(&["acme/Heron-9B-Base", "jo/Otter-7B"]))];
    assert_eq!(
        name(&copy, &["packer/Heron-GGUF"]),
        of("heron-9b", "acme/Heron-9B"),
        "a model with scores of its own, however made"
    );
    assert_eq!(name(&[("jo/Mix-GGUF", CardBase::Several)], &["jo/Mix-GGUF"]), BenchName::Nobodys);
    let mixed = [("a/Mix-i1-GGUF", packed("jo/Mix-GGUF")), ("jo/Mix-GGUF", CardBase::Several)];
    assert_eq!(name(&mixed, &["a/Mix-i1-GGUF"]), BenchName::Nobodys, "a copy of a folder of several models");
}

/// Both ways to a changed model: its copy, and a copy of its copy, whose last card it is.
const COPIES: [&str; 2] = ["one/Copy-GGUF", "two/Copy-i1-GGUF"];

/// The name of each of the copies of `repo`, whose card says `said`.
fn of_copies(repo: &str, said: &CardBase) -> [BenchName; 2] {
    let chain = [(COPIES[1], packed(COPIES[0])), (COPIES[0], packed(repo)), (repo, said.clone())];
    COPIES.map(|copy| name(&chain, &[copy]))
}

#[test]
fn a_copy_of_a_changed_model_that_goes_by_its_bases_name_bears_no_scores() {
    let nobodys = [BenchName::Nobodys, BenchName::Nobodys];
    // One base of the same name is enough, among others, with a tail that is no part of a name, or of the time when a model had no author.
    for bases in [&["acme/Otter-7B"][..], &["jo/Heron-9B", "ACME/otter-7b"], &["acme/Otter-7B-Instruct"], &["Otter-7B"]] {
        assert_eq!(of_copies("tuner/Otter-7B", &changed(bases)), nobodys, "made out of {bases:?}");
    }
    let own = |repo: &str, slug: &str| [of(slug, repo), of(slug, repo)];
    // The author's own base goes by the same name here, and the sources measured the finished model.
    assert_eq!(of_copies("Acme/Otter-7B-it", &changed(&["acme/Otter-7B"])), own("Acme/Otter-7B-it", "otter-7b"));
    assert_eq!(
        of_copies("tuner/Otter-Pro", &changed(&["acme/Otter-7B"])),
        own("tuner/Otter-Pro", "otter-pro"),
        "a name of its own"
    );
    assert_eq!(of_copies("tuner/Otter-7B", &changed(&[])), own("tuner/Otter-7B", "otter-7b"), "the card names no base");
    // The sources call a model of the table by the name that stands there.
    for (excepted, slug) in Naming::EXCEPTIONS.into_iter().filter_map(|(repo, slug)| Some((repo, slug?))) {
        assert_eq!(of_copies(&format!("tuner/{slug}"), &changed(&[excepted])), nobodys, "made out of {excepted}");
    }
}

#[test]
fn a_copy_of_a_folder_of_several_models_bears_no_scores_however_far_it_is() {
    assert_eq!(of_copies("jo/Otter-7B", &CardBase::Several), [BenchName::Nobodys, BenchName::Nobodys]);
}

#[test]
fn a_model_a_part_was_taken_out_of_bears_no_scores_and_neither_do_the_copies_of_it() {
    let chain = [("two/Otter-i1-GGUF", packed("one/Otter-GGUF")), ("one/Otter-GGUF", packed("acme/Otter-7B"))];
    // The folder's own card says it, its base's card alone, and the card of its base's base alone.
    for folder in ["acme/Otter-7B", "one/Otter-GGUF", "two/Otter-i1-GGUF"] {
        let of_the_end = |said: CardBase| [chain[0].clone(), chain[1].clone(), ("acme/Otter-7B", said)];
        let pruned = way(&of_the_end(CardBase::Pruned), &[folder]);
        assert_eq!(pruned.name, BenchName::Nobodys, "{folder}");
        assert_eq!(
            pruned.cards.last().map(String::as_str),
            Some("acme/Otter-7B"),
            "{folder}: the card that says it is asked for"
        );
        assert_eq!(name(&of_the_end(CardBase::Unsaid), &[folder]).slug(), Some("otter-7b"), "negative: {folder}");
        assert_eq!(name(&chain, &[folder]).slug(), Some("otter-7b"), "negative: {folder}, the card did not come");
    }
}

#[test]
fn a_card_with_no_base_and_a_card_that_did_not_come_leave_the_name_as_it_was() {
    assert_eq!(name(&[("acme/Otter-7B-GGUF", CardBase::Unsaid)], &["acme/Otter-7B-GGUF"]), own("otter-7b"));
    let silent = way(&[], &["acme/Otter-7B-GGUF"]);
    assert_eq!(silent, Way { name: own("otter-7b"), cards: vec!["acme/Otter-7B-GGUF".to_string()] }, "and it is asked for");
    let half = way(&[("a/Otter-i1-GGUF", packed("acme/Otter-7B"))], &["a/Otter-i1-GGUF"]);
    assert_eq!(half.name, of("otter-7b", "acme/Otter-7B"), "the base is known, though not what it is made of");
    assert_eq!(half.cards, ["a/Otter-i1-GGUF", "acme/Otter-7B"]);
    assert_eq!(way(&[], &["acme/Otter 7B"]).cards, Vec::<String>::new(), "no repository is called so: nothing to ask");
}

#[test]
fn authors_of_one_folder_give_it_a_name_only_when_they_agree() {
    let said = [
        ("one/Otter-GGUF", packed("acme/Otter-7B")),
        ("two/Otter-GGUF", packed("acme/Otter-7B")),
        ("three/Otter-GGUF", packed("acme/Otter-9B")),
        ("four/Otter-GGUF", changed(&["acme/Otter-7B"])),
        // Called as the model the first two packed, and another one.
        ("five/Otter-GGUF", packed("tuner/Otter-7B")),
        ("six/Otter-GGUF", packed("ACME/Otter-7b")),
    ];
    let agreed = way(&said, &["one/Otter-GGUF", "two/Otter-GGUF"]);
    assert_eq!(agreed.name, of("otter-7b", "acme/Otter-7B"));
    assert_eq!(agreed.cards, ["one/Otter-GGUF", "acme/Otter-7B", "two/Otter-GGUF", "acme/Otter-7B"], "the cards of both");
    for other in ["three/Otter-GGUF", "four/Otter-GGUF", "five/Otter-GGUF", "silent/Otter-GGUF"] {
        assert_eq!(name(&said, &["one/Otter-GGUF", other]), BenchName::Nobodys, "{other}");
        assert_eq!(name(&said, &[other, "one/Otter-GGUF"]), BenchName::Nobodys, "{other}, the other way round");
    }
    assert_eq!(
        name(&said, &["one/Otter-GGUF", "six/Otter-GGUF"]),
        of("otter-7b", "acme/Otter-7B"),
        "one repository in other capitals"
    );
    // The base one of them names is the base of the name, whichever stands first.
    let said = [("one/Otter-7B-GGUF", packed("acme/Otter-7B")), ("two/Otter-7B-GGUF", CardBase::Unsaid)];
    for repos in [["one/Otter-7B-GGUF", "two/Otter-7B-GGUF"], ["two/Otter-7B-GGUF", "one/Otter-7B-GGUF"]] {
        assert_eq!(name(&said, &repos), of("otter-7b", "acme/Otter-7B"));
    }
}

#[test]
fn a_folder_of_no_author_goes_by_its_own_name() {
    let (memory, cards) = (BenchMemory::new().unwrap(), HashMap::new());
    let naming = Naming { memory: &memory, cards: &cards };
    let folder = |name: &str| naming.of_folder(name, &[]);
    assert_eq!(folder("Otter-7B-Q4"), Way { name: own("otter-7b"), cards: Vec::new() });
    assert_eq!(folder("Otter-7B-abliterated-GGUF").name, BenchName::Nobodys);
}

#[test]
fn nominations_aliases_are_specific_to_one_site() {
    let names = [("site-a", "river", "river-v2")];
    assert_eq!(Naming::at("site-a", "river", &names), "river-v2");
    assert_eq!(Naming::at("site-b", "river", &names), "river");
}
