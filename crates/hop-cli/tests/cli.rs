use std::fs;
use std::path::PathBuf;

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::{tempdir, TempDir};

struct Env {
    _tmp: TempDir,
    home: PathBuf,
    xdg: PathBuf,
    work: PathBuf,
}

fn setup() -> Env {
    let tmp = tempdir().unwrap();
    let home = tmp.path().join("home");
    let xdg = tmp.path().join("xdg");
    let work = tmp.path().join("work");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&xdg).unwrap();
    fs::create_dir_all(work.join("proj")).unwrap();
    Env {
        _tmp: tmp,
        home,
        xdg,
        work,
    }
}

fn std_cmd(env: &Env) -> std::process::Command {
    let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_hop"));
    cmd.env("HOME", &env.home)
        .env("XDG_CONFIG_HOME", &env.xdg)
        .current_dir(&env.work);
    cmd
}

fn hop(env: &Env) -> Command {
    Command::from_std(std_cmd(env))
}

fn canon(env: &Env, rel: &str) -> String {
    fs::canonicalize(env.work.join(rel))
        .unwrap()
        .display()
        .to_string()
}

#[test]
fn add_then_path_prints_canonical_path() {
    let env = setup();
    hop(&env).args(["add", "proj", "proj"]).assert().success();
    hop(&env)
        .args(["path", "proj"])
        .assert()
        .success()
        .stdout(format!("{}\n", canon(&env, "proj")));
}

#[test]
fn add_defaults_to_current_directory() {
    let env = setup();
    hop(&env)
        .current_dir(env.work.join("proj"))
        .args(["add", "here"])
        .assert()
        .success();
    hop(&env)
        .args(["path", "here"])
        .assert()
        .success()
        .stdout(format!("{}\n", canon(&env, "proj")));
}

#[test]
fn add_existing_requires_force() {
    let env = setup();
    hop(&env).args(["add", "a", "proj"]).assert().success();
    hop(&env)
        .args(["add", "a", "proj"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("already exists"));

    fs::create_dir(env.work.join("other")).unwrap();
    hop(&env)
        .args(["add", "a", "other", "--force"])
        .assert()
        .success();
    hop(&env)
        .args(["path", "a"])
        .assert()
        .success()
        .stdout(format!("{}\n", canon(&env, "other")));
}

#[test]
fn invalid_and_reserved_names_are_usage_errors() {
    let env = setup();
    hop(&env)
        .args(["add", "Foo"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("lowercase"));
    hop(&env)
        .args(["add", "list"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("reserved"));
}

#[test]
fn add_missing_directory_exits_4() {
    let env = setup();
    hop(&env)
        .args(["add", "x", "nope"])
        .assert()
        .code(4)
        .stderr(predicate::str::contains("not a directory"));
}

#[test]
fn path_unknown_exits_3() {
    let env = setup();
    hop(&env)
        .args(["path", "nothing"])
        .assert()
        .code(3)
        .stderr(predicate::str::contains("not found"));
}

#[test]
fn prefix_resolves_and_ambiguous_exits_5() {
    let env = setup();
    for name in ["term2026-a", "term2026-b", "solo-x"] {
        hop(&env).args(["add", name, "proj"]).assert().success();
    }

    hop(&env).args(["path", "solo"]).assert().success();
    hop(&env)
        .args(["path", "term2026"])
        .assert()
        .code(5)
        .stderr(predicate::str::contains("term2026-a").and(predicate::str::contains("term2026-b")));
}

#[test]
fn missing_target_exits_4_with_hint() {
    let env = setup();
    hop(&env).args(["add", "proj", "proj"]).assert().success();
    fs::remove_dir(env.work.join("proj")).unwrap();

    hop(&env)
        .args(["path", "proj"])
        .assert()
        .code(4)
        .stdout(predicate::str::is_empty())
        .stderr(
            predicate::str::contains("missing directory").and(predicate::str::contains("hint:")),
        );
}

#[test]
fn go_behaves_like_path() {
    let env = setup();
    hop(&env).args(["add", "proj", "proj"]).assert().success();
    hop(&env)
        .args(["go", "proj"])
        .assert()
        .success()
        .stdout(format!("{}\n", canon(&env, "proj")));
}

#[test]
fn rm_removes_bookmark_but_not_directory() {
    let env = setup();
    hop(&env).args(["add", "a", "proj"]).assert().success();
    hop(&env)
        .args(["add", "term2026-a", "proj"])
        .assert()
        .success();

    hop(&env).args(["rm", "a"]).assert().success();
    hop(&env).args(["path", "a"]).assert().code(3);
    assert!(env.work.join("proj").is_dir());

    // rm needs the exact name: a prefix must never delete anything.
    hop(&env).args(["rm", "term2026"]).assert().code(3);
    hop(&env).args(["path", "term2026-a"]).assert().success();
    hop(&env).args(["rm", "missing"]).assert().code(3);
}

#[test]
fn list_prints_sorted_names_and_paths() {
    let env = setup();
    hop(&env).args(["add", "b", "proj"]).assert().success();
    hop(&env).args(["add", "a", "proj"]).assert().success();

    hop(&env)
        .args(["list", "--names"])
        .assert()
        .success()
        .stdout("a\nb\n");
    hop(&env)
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains(canon(&env, "proj")));
}

#[test]
fn concurrent_processes_lose_nothing() {
    let env = setup();
    let children: Vec<_> = (0..8)
        .map(|i| {
            let mut cmd = std_cmd(&env);
            cmd.args(["add", &format!("p{i}"), "proj"]);
            cmd.spawn().unwrap()
        })
        .collect();
    for mut child in children {
        assert!(child.wait().unwrap().success());
    }

    hop(&env)
        .args(["list", "--names"])
        .assert()
        .success()
        .stdout("p0\np1\np2\np3\np4\np5\np6\np7\n");
}

#[test]
fn version_flag_works() {
    let env = setup();
    hop(&env)
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::starts_with("hop "));
}

#[test]
fn tag_adds_sorted_deduplicated_tags() {
    let env = setup();
    hop(&env).args(["add", "a", "proj"]).assert().success();
    hop(&env)
        .args(["tag", "a", "beta", "alpha", "beta"])
        .assert()
        .success()
        .stdout("Tags for 'a': alpha, beta\n");
    hop(&env)
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("#alpha #beta"));
}

#[test]
fn untag_removes_tags() {
    let env = setup();
    hop(&env).args(["add", "a", "proj"]).assert().success();
    hop(&env)
        .args(["tag", "a", "alpha", "beta"])
        .assert()
        .success();
    hop(&env)
        .args(["untag", "a", "alpha", "missing"])
        .assert()
        .success()
        .stdout("Tags for 'a': beta\n");
    hop(&env)
        .args(["untag", "a", "beta"])
        .assert()
        .success()
        .stdout("Tags for 'a': (none)\n");
}

#[test]
fn tag_validates_input_and_requires_exact_name() {
    let env = setup();
    hop(&env)
        .args(["add", "term2026-a", "proj"])
        .assert()
        .success();

    // A prefix is not enough for mutating commands.
    hop(&env).args(["tag", "term2026", "x"]).assert().code(3);
    hop(&env)
        .args(["tag", "term2026-a", "Beta"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("lowercase"));
    // No tags given.
    hop(&env).args(["tag", "term2026-a"]).assert().code(2);
}

#[test]
fn archive_hides_bookmark_but_exact_name_still_jumps() {
    let env = setup();
    hop(&env).args(["add", "keep", "proj"]).assert().success();
    hop(&env)
        .args(["add", "old-proj", "proj"])
        .assert()
        .success();
    hop(&env)
        .args(["archive", "old-proj"])
        .assert()
        .success()
        .stdout("Archived 'old-proj'\n");

    hop(&env)
        .args(["list", "--names"])
        .assert()
        .success()
        .stdout("keep\n");
    hop(&env)
        .args(["list", "--all", "--names"])
        .assert()
        .success()
        .stdout("keep\nold-proj\n");
    hop(&env)
        .args(["list", "--all"])
        .assert()
        .success()
        .stdout(predicate::str::contains("[archived]"));

    hop(&env).args(["path", "old-proj"]).assert().success();
    hop(&env).args(["path", "old"]).assert().code(3);

    hop(&env).args(["unarchive", "old-proj"]).assert().success();
    hop(&env)
        .args(["list", "--names"])
        .assert()
        .success()
        .stdout("keep\nold-proj\n");
}

#[test]
fn archive_requires_exact_name() {
    let env = setup();
    hop(&env).args(["add", "keep", "proj"]).assert().success();
    hop(&env).args(["archive", "ke"]).assert().code(3);
    hop(&env).args(["archive", "nothing"]).assert().code(3);
    hop(&env).args(["unarchive", "nothing"]).assert().code(3);
}

#[test]
fn list_filters_by_tag() {
    let env = setup();
    hop(&env).args(["add", "a", "proj"]).assert().success();
    hop(&env).args(["add", "b", "proj"]).assert().success();
    hop(&env).args(["tag", "a", "work"]).assert().success();
    hop(&env).args(["tag", "b", "home"]).assert().success();

    hop(&env)
        .args(["list", "--names", "--tag", "work"])
        .assert()
        .success()
        .stdout("a\n");
    hop(&env)
        .args(["list", "--names", "--tag", "nope"])
        .assert()
        .success()
        .stdout(predicate::str::is_empty());
}

#[test]
fn list_json_is_valid_and_complete() {
    let env = setup();
    hop(&env)
        .args(["list", "--json"])
        .assert()
        .success()
        .stdout("[]\n");

    hop(&env).args(["add", "a", "proj"]).assert().success();
    hop(&env).args(["tag", "a", "work"]).assert().success();
    let out = hop(&env)
        .args(["list", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let value: serde_json::Value = serde_json::from_slice(&out).unwrap();

    assert_eq!(value.as_array().unwrap().len(), 1);
    let item = &value[0];
    assert_eq!(item["name"], "a");
    assert_eq!(item["path"], canon(&env, "proj"));
    assert_eq!(item["tags"][0], "work");
    assert_eq!(item["archived"], false);
    assert!(item["last_used_at"].is_null());
    assert!(item["created_at"].as_str().unwrap().ends_with('Z'));

    hop(&env)
        .args(["list", "--json", "--names"])
        .assert()
        .code(2);
}
