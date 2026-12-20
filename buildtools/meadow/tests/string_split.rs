//! `stringSplit`, the primitive `Std.String.split` is: the same pieces on
//! every engine -- each from code of its own in a process of its own -- for
//! the edges a split has (a separator at either end, two together, one longer
//! than a byte, none at all, an empty one, text past ASCII), and for a string
//! cut into more pieces than a nursery holds, which is where an engine that
//! moves what it allocates has to have made room for all of them first.

/// Every way the Rust `meadow` runs a program, debug and release.
const ENGINES: [&[&str]; 7] = [
    &["--backend", "vm"],
    &["--backend", "jit"],
    &["--backend", "aot"],
    &["--cek"],
    &["--runtime", "silo"],
    &["--release"],
    &["--release", "--runtime", "silo"],
];

/// A package of `main` in a scratch directory of its own, gone when it is
/// dropped.
fn package(name: &str, main: &str) -> meadow_scratch::Scratch {
    let dir = meadow_scratch::scratch!("meadow-split-{name}-{}", std::process::id());
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("Meadow.toml"),
        format!("[package]\nname = \"{name}\"\n"),
    )
    .unwrap();
    std::fs::write(dir.join("src/Main.mw"), main).unwrap();
    dir
}

/// What `meadow run` with `engine` printed, on each stream, and its status.
fn run(dir: &std::path::Path, engine: &[&str]) -> (String, String, Option<i32>) {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_meadow"))
        .current_dir(dir)
        .arg("run")
        .args(engine)
        .arg(".")
        .output()
        .expect("the meadow binary runs");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code(),
    )
}

#[test]
fn split_cuts_the_same_pieces_on_every_engine() {
    // Each split shown with its pieces bracketed, so an empty one is seen.
    let dir = package(
        "Edges",
        "use Std.String as Str\n\
         use Std.Collections.Vector as V\n\n\
         fun shown xs = Str.join \"|\" (V.map (\\x -> \"[${x}]\") xs)\n\n\
         fun main () =\n  \
         let _ = println (shown (Str.split \",\" \"a,b,c\")) in\n  \
         let _ = println (shown (Str.split \",\" \",a,,b,\")) in\n  \
         let _ = println (shown (Str.split \",\" \"\")) in\n  \
         let _ = println (shown (Str.split \"::\" \"a::b:::c\")) in\n  \
         let _ = println (shown (Str.split \"\" \"abc\")) in\n  \
         let _ = println (shown (Str.split \"—\" \"é—ü—\")) in\n  \
         let _ = println (shown (Str.lines \"one\\ntwo\\n\")) in\n  \
         -- The primitive itself, as an array.\n  \
         println (arrayLen (stringSplit \"x y z\" \" \"))\n",
    );
    let want = "[a]|[b]|[c]\n\
                []|[a]|[]|[b]|[]\n\
                []\n\
                [a]|[b]|[:c]\n\
                [abc]\n\
                [é]|[ü]|[]\n\
                [one]|[two]\n\
                3\n";
    for engine in ENGINES {
        let (out, err, status) = run(&dir, engine);
        assert_eq!(
            (out.as_str(), status),
            (want, Some(0)),
            "{engine:?}: stderr {err}"
        );
    }
}

#[test]
fn a_split_into_more_pieces_than_a_nursery_holds_keeps_every_one() {
    // 100,000 pieces of up to four bytes: an array of 100,000 fields and a
    // string in each, some three megabytes made by one call, past what a 2MB
    // nursery holds. Every piece is read back after, so one that moved under the
    // array, or was never made, shows.
    let dir = package(
        "Many",
        "use Std.String as Str\n\
         use Std.Collections.Vector as V\n\n\
         fun main () =\n  \
         let text = Str.join \" \" (V.map (\\i -> \"w${i % 1000}\") (V.range 0 100000)) in\n  \
         let words = Str.split \" \" text in\n  \
         let bytes = V.foldl (\\acc w -> acc + Str.byteLength w) 0 words in\n  \
         let _ = println (V.len words) in\n  \
         let _ = println bytes in\n  \
         let _ = println (V.getOr \"\" words 99999) in\n  \
         println (Str.join \" \" words == text)\n",
    );
    // 100 rounds of w0..w999: 10 + 90*2 + 900*3 digits each, plus the `w`.
    let bytes = 100 * (10 + 90 * 2 + 900 * 3) + 100_000;
    let want = format!("100000\n{bytes}\nw999\nTrue\n");
    for engine in ENGINES {
        let (out, err, status) = run(&dir, engine);
        assert_eq!(
            (out.as_str(), status),
            (want.as_str(), Some(0)),
            "{engine:?}: stderr {err}"
        );
    }
}
