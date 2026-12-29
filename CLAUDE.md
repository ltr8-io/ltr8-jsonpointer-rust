# ltr8-jsonpointer — RFC 6901 JSON Pointer

A Rust library that reads and writes JSON Pointers and their URI fragment identifiers, strictly.

`src/read.rs` judges a text in layers, `src/pointer.rs` holds `JsonPointer`, `src/format.rs` the
format, its options, its reads and writes and the judging of a length, `src/sink.rs` what a write
appends to, `src/token.rs` the questions of a token, `src/error.rs` the refusals, and `src/lib.rs`
the exports. `examples/measure.rs` measures time and
memory.

`README.md` is the account a consumer reads.

This repository is the Rust port of the ltr8-jsonpointer project, one library in several languages,
managed from its hub, `../ltr8-jsonpointer`
([ltr8-io/ltr8-jsonpointer](https://github.com/ltr8-io/ltr8-jsonpointer)). The hub holds what every
port shares:

- the issues, for every port: this repository takes none and keeps no list of outstanding work;
- `conformance/` — the suite that says the ports agree;
- `docs/surface.md` — each question's name in each language;
- `docs/differences.md` — the differences that are deliberate;
- `docs/releasing.md` — the rules every release keeps.

Five rules are the project's:

- **No port is the reference.** RFC 6901 is. Where two ports differ is settled by reading the RFC,
  and never by what another port answers. What the hub does not answer is asked there.
- **The value's type is the language's, where it has one.** Rust has no type for a JSON Pointer,
  so `JsonPointer` is a struct of the library's that holds the text. A text is anything that gives
  its bytes, and a token is a `str`. The library reads UTF-8 and percent-encoding itself, and
  never calls a host function that reads more than the RFC does.
- **A read refuses with a typed error** that carries a stable reason and an index, or the bound
  broken with its count and figure. They are the contract between ports; the message is this
  port's own. No read or write panics. A caller's own error is made from it at the call, with
  `map_err`: the format takes no refusal of the caller's.
- **A change starts from an issue at the hub**, which a commit and a pull request name as
  `Refs ltr8-io/ltr8-jsonpointer#N` and never close: an issue that names ports is closed at the
  hub, when its fix is released in every port it names. No issue is opened here, and no pull
  request is taken from outside the project (`CONTRIBUTING.md`): a change is made in every port at
  once.
- **The ports agree on `MAJOR.MINOR`, and the patch is this port's own.** `Cargo.toml` holds the
  version last agreed for release; publishing is the owner's act (Releasing).

## Build

**This list is the CI job, in order** (`.github/workflows/ci.yml`).

```bash
./scripts/fetch-references.sh    # the hub's suite, at its pinned commit
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps
cargo build --locked --target thumbv7m-none-eabi    # a target with no standard library
./scripts/test-lowest.sh    # the tests, on the oldest serde_json that Cargo.toml admits
```

CI runs the job on Rust 1.85, the oldest `Cargo.toml` admits, and on the newest released. The
toolchains come from the `rustup` on the runner, and no action but the checkout is used. A
toolchain is named on the command line to run another than the default: `cargo +1.85 test`. The
test of `tests/limits.rs` that refuses a text of 1 GiB makes it of zero bytes, which no read
touches.

The suite is pinned by its commit in `scripts/fetch-references.sh`, and moving it is a change like
any other. **A suite that is not fetched fails the tests**, and is never skipped.
`LTR8_HUB_JSONPOINTER` names another checkout of the hub, so that the port is tested on a change to
the suite before the pin moves; a checkout at another commit than the pin, or changed from its
commit, is a fault and skips nothing.

The suite's reader is `tests/reader/`, the reader of case format version 3 that every Rust port
shares: its files are the same bytes in each, name no library, and are copied, never edited here
alone. `tests/hub/adapter.rs` is this port's adapter, the one file of the reader that names the
library, and `tests/hub/counts.rs` the figures of a run at the pin, which the run holds exactly;
`LTR8_WRITE_COUNTS=<file> cargo test --test hub` writes them after a change. The test `hub` has a
runner of its own, which runs every test or none: a filter, `--skip`, `--exact` and `--ignored` fail
the run. So `cargo test <filter>` fails, at the target `hub`, whatever the filter matches elsewhere;
a filter is given to one target, as `cargo test --lib <filter>` or `cargo test --test <name>
<filter>`. Its tests plant wrong answers in the port's answers, in the README and, through the
hub's own tool (`conformance/tools/ltr8cases.py plant`), in a copy of the suite, and fail unless
the reader fails; and each hold of the reader, turned off by its name, is proved by a plant that
passes only then (`each_hold_turned_off_lets_a_plant_pass`). The hub's tool runs on the Python that
`LTR8_HUB_TOOLS_PYTHON` names, or `python3`, which must be 3.13 or later; an older one fails the
tests that ask it. A copy is made under the temporary directory, which `TMPDIR` names. The tests
build at `opt-level = 1`, by `[profile.test]` in `Cargo.toml`, which changes no build that a
dependent of the crate makes.

**Time and memory are measured, and no test holds a clock.** `cargo build --release --example
measure`, then `measure <what> <octets>` under `/usr/bin/time -l` (macOS) or `-v` (Linux). The
README's figures are from it. Run it again before the README's figures are changed.

`Cargo.lock` is committed, so that a dependency's new version breaks no build here. A change moves
it. Those who use the library resolve their own.

## A change

All work goes through a pull request: a branch off `main`, a pull request against `main`, and
nothing committed to `main` directly. A commit to a branch waits for nothing. A pull request of code
is reviewed by someone who did not write it. Whoever writes a change does not merge it.

Before a pull request, run these and report the results:

1. **The CI job, every step and in its order** (Build), on both versions of Rust. Count the tests
   that ran, and the suite's cases.
2. **A fix's test fails without the fix.** Undo the change in a copy, run the new test, watch it
   fail.
3. **Comments in every edited file say why, never what** (Conventions).
4. **`README.md` and `CHANGELOG.md` say what the library now does**, where a caller can see the
   change.
5. **Each invariant below still names the test that holds it**, and each is broken once, in a copy,
   to see that test fail.
6. **A change to the surface** is a change to the hub's `docs/surface.md` too.

A commit ends with `Refs ltr8-io/ltr8-jsonpointer#N`, where the hub has an issue, then the
co-author line. CI is matched to the head commit: `gh run list --commit "$(git rev-parse HEAD)"`.

## Releasing

A release waits for the owner's word, and publishing is the owner's own act. A published version is
permanent: crates.io makes a version public at once and holds nothing for a review, and a yank
stops new dependents and deletes nothing. So the owner approves before it is published. A minor or
major version is the project's, released in every port together under the hub's
`docs/releasing.md`; a patch is this port's own, released here alone by the same steps.

1. On the owner's word for the version, a pull request sets `version` in `Cargo.toml` and
   `Cargo.lock`, removes `publish = false`, gives the changelog's `## Unreleased` its version and
   day, and gives the README its install line in place of "Nothing is released yet." It is merged,
   and CI is green for its merge commit on `main`, matched by SHA. That commit is tagged
   `v<version>`.
2. The owner reviews `cargo package --list`, which names the files of the archive, and the archive
   itself in `target/package/`, which `cargo package --locked` writes.
3. From the tagged commit, the owner runs `cargo publish --locked` by hand with a token of their
   own. crates.io has no pending publisher, so the first version cannot be published by a
   workflow, and nothing but publishing takes the name.
4. Trusted publishing and `release.yml`, on a pushed tag `v*`, follow for the second version, as
   `docs/port-setup.md` of ltr8-io-standards lists under Rust, Release.

## Conventions

- One runtime dependency, ltr8-unicode-units 1.0, and `serde_json` the only dev-dependency, at
  1.0.30. The oldest of each is tested (`scripts/test-lowest.sh`). `#![no_std]` with `alloc`, and
  no unsafe code in the library, which `src/lib.rs` forbids by a line a test requires
  (`the_library_forbids_unsafe_code_by_its_own_line`). `Cargo.toml` denies it elsewhere, and
  `tests/allocations.rs` alone allows it, for an allocator that counts.
- **A comment says why, never what.** Present tense, current contract: no dates, no "used to", no
  "no longer". An edit deletes the comments it makes untrue. The public surface is the one place a
  comment says what.
- A behaviour is pinned by a test that asserts results exactly: the whole answer, not that it
  contains or is shorter than.
- No literal control, BOM, NEL, LS or PS character in source or tests: an escape.
- Prose wraps at 100 columns, tables and URLs apart, in `CLAUDE.md`, `NOTICE` and the workflow too.
  `rustfmt` wraps no comment, so the length of one is checked by hand.
- Every public type has `Debug`, which `Cargo.toml`'s lint holds.
- An operator of a shift beside `|` or `&` is parenthesized, which Rust 1.85's `clippy` asks.

## Invariants

Each is easy to break silently; the test that holds it is named.

- **Every case of the hub's suite runs and passes, but the 136 of `lone_surrogates`**, which the
  port declares it lacks, with the 30 of `LONE_SURROGATE` among them: no `str` of Rust's holds a
  lone surrogate, so neither a text nor a token to write that has one can be made. The 522 of
  `octets` run too, since a read takes bytes that are no UTF-8. The cases run and skipped, and every
  question asked, are held exactly to `tests/hub/counts.rs`, and the README's table of capabilities
  to the cases each marks. The 4 cases that state an option below 0 build no options, since a `u64`
  cannot hold one: the run counts them as asked nothing by a stated cause, and lists them under
  `NOT HELD` (`the_suite_passes`). Each case is asked of every entry point its shape requires,
  which `tests/hub/adapter.rs` states and `tests/hub/counts.rs` counts exactly: every read of a
  text, its octets and a range of each, every quiet read, check and fold, every write by value, by
  parts and by text into a `String` and a `Vec<u8>`, the read back of what is written, and the
  questions of the README's own sections, the parent, the child and the tokens of every pointer
  read among them.
  A wrong answer of each entry point, a figure of a refusal, a write, a question left unasked and
  each plant of the hub's tool are found (`tests/reader/hub_tests.rs`), and so is each hold of the
  reader turned off (`each_hold_turned_off_lets_a_plant_pass`).
- **The length is judged first, from the length of the text alone**: a text past a limit, or short
  of one, is refused for that whatever else is wrong (`the_length_is_refused_whatever_else_is_wrong`
  and the suite's `choice-length-limit`). The length is counted in code points by
  ltr8-unicode-units, which reads nothing of a text that its size settles
  (`the_length_is_judged_in_code_points`, a unit test of `src/format.rs`), and a text of 1 GiB of
  zeros that no read touches is refused for its length
  (`a_text_of_any_size_is_refused_for_its_size_alone`).
- **The default maximum is 1,024 code points for a pointer and 8,192 for a fragment, and the
  upper bounds are 8,192 and 65,536**, each read at its size and one more, through every read
  (`a_pointer_of_1024_code_points_is_read_and_one_more_is_refused`,
  `each_maximal_subpart_of_octets_that_are_no_utf8_counts_one_code_point`,
  `a_fragment_of_8192_octets_is_read_and_one_more_is_refused`,
  `the_upper_bounds_are_read_and_one_more_is_refused`). A range of a larger text is held to its own
  length (`a_range_is_held_to_its_own_length`).
- **A text is counted as it is written**, `~0` as two and `%C3%A9` as six, and a character as one,
  whatever its octets (the same tests, and
  `a_text_shorter_than_min_length_is_refused_and_one_as_long_is_read`).
- **Options that are not allowed or admit nothing make no format**, with the message that says
  which, and options that admit something do (`options_that_admit_nothing_make_no_format`,
  `options_that_admit_something_make_a_format`, `the_bound_and_the_default_are_each_kinds_own`). A
  setter called twice keeps the second (`an_option_given_twice_keeps_the_second`). The accessors
  answer the options in force, and a format built again from them is equal
  (`a_format_built_again_from_its_accessors_is_equal`,
  `two_formats_are_equal_where_their_options_in_force_are`).
- **The reads of one format agree**: `read`, `read_str`, `read_value`, each `try_` form and
  `is_valid` read the same texts and refuse each with the same error (`tests/hub`, of every case;
  `every_read_of_a_text_octets_and_a_slice_answers_alike`). `read_str` answers the caller's
  own text, borrowed (`the_text_as_given_is_the_callers_own`), and the fold is called once a token,
  in order, never for a text refused (`the_fold_is_handed_each_token_once_in_order`).
- **The write rule**: what a format reads it writes, to a text that reads back to an equal
  pointer, but where a bound on the length judges the spelling; a write is held to the bounds by
  what it would append, and a refused write appends nothing
  (`what_a_format_reads_it_writes_but_where_a_length_judges_the_spelling`,
  `a_write_is_held_to_the_bounds_and_a_refused_one_writes_nothing`, and each accepted case of the
  suite in `tests/hub`). `write_str` writes the text as given where `read_str` reads it, and
  refuses it with the read's error, its index too, which `tests/hub` asks of every case of a text
  (`the_text_as_given_is_written_where_it_is_read`,
  `a_ranged_write_of_a_text_gives_the_reads_index_of_the_same_range`). A write is asked under every
  format of the suite's options (`a_write_is_asked_under_every_format_of_the_suites_options`), keeps
  what the sink held and changes nothing when refused
  (`a_write_keeps_what_the_sink_held_and_a_refused_one_changes_nothing`), and is handed the default
  values (`a_write_is_handed_the_default_values_and_answers_them`).
- **A check of a write counts no further than the first character that takes it past `max_length`**,
  and a refused write counts the whole text for its error
  (`a_length_is_counted_no_further_than_past_its_most`, a unit test of `src/format.rs`,
  `a_check_of_tokens_counts_no_further_than_past_its_bound`,
  `a_write_far_past_its_bound_is_refused_with_its_whole_count`). A check answers as its write and
  its read, and allocates nothing (`a_check_answers_as_its_write_and_read_and_allocates_nothing`).
- **A caller binds one read and one write a type**, its own type through `read_value` and
  `write_parts`, and makes its own error at the call (`tests/tie.rs`,
  `a_caller_makes_its_own_error_holding_its_own_text`).
- **The layers are the grammar of a fragment, the encoding, then the start and the escapes**, and
  the first fault of the lowest layer that has one is the refusal
  (`the_encoding_is_judged_before_the_start_and_the_escape`, the suite's `first-fault`, and
  `random_texts_are_read_as_a_second_reading_reads_them`).
- **The encoding is Table 3-7's, and its index is the first octet of the sequence that is not
  well-formed**, in a fragment the `%` that writes it
  (`octets_that_are_no_utf8_are_refused_by_every_entry_point_as_a_pointer`,
  `octets_that_are_no_utf8_are_refused_in_a_fragment_where_they_are_encoded`,
  `octets_beyond_ascii_are_raw_characters_the_fragment_refuses`, and the suite's `octets` and
  `percent-utf8`). Every entry point that takes octets is asked of each kind, alone and as a range
  of a larger text.
- **An index counts bytes from the start of what is given**, and stands before a character (the
  suite, which converts each stated index to bytes, and `tests/second_reading.rs`). A range of a
  larger text is read as if it were alone, which the type of a slice guarantees and the reader asks
  of every case.
- **A pointer has one text, which is its value**: two pointers are equal where their texts are and
  have one hash, and no list that a caller holds changes one
  (`equal_pointers_have_one_hash_and_the_others_are_apart`,
  `no_list_a_caller_holds_changes_a_pointer`). The tokens are decoded from the left, `~01` is
  `~1` (`a_pointer_is_made_of_tokens`, the suite's `escapes`).
- **The pointer of no token has no parent**, and every other has one whose child with the last token
  is the pointer (`the_pointer_of_no_token`,
  `the_parent_drops_the_last_token_and_the_child_adds_one`).
- **A fragment is written with the fewest encodings, in upper-case digits, and read with any**
  (`a_fragment_is_written_with_the_fewest_encodings_and_read_with_any`,
  `each_ascii_character_as_a_token`, the suite's `fragment-spellings` and `writes`).
- **A token is an array index as section 4 says, ASCII digits and no leading zero, and its value is
  held to 2^53 - 1** (`tokens_are_judged_as_section_4_says`,
  `only_a_hyphen_is_the_element_after_the_last`, `every_ascii_character_alone`).
- **Every read agrees with a second reading** of random and of every short text, of random tokens,
  and the text written reads back (`tests/second_reading.rs`, all four tests).
- **A refusal says what it says, and holds nothing of the text**: each message and each `Debug` is
  compared whole (`a_refusal_of_the_syntax_says_what_and_where_and_nothing_of_the_text`,
  `a_refusal_holds_nothing_of_the_text`, `a_refusal_of_an_option_names_the_option`,
  `a_build_refusal_says_why_and_a_format_shows_its_options`).
- **`Reason`, `Constraint` and `JsonPointerParserError` are `#[non_exhaustive]`**, and so are the
  two variants of `JsonPointerParserError`, which a `compile_fail` doctest on the type holds: a
  program cannot make one. `BuildError`'s field and `JsonPointer`'s are private, held by a
  `compile_fail` doctest each (`the_errors_and_their_enums_may_gain_a_member`).
- **Every setter, `build` and the builders are `const`**, so a `static` holds a format that uses
  both options (`a_format_and_a_builder_can_be_constants`), and one format is shared between
  threads unchanged (`a_format_is_shared_between_threads_and_does_not_change`). Every public type
  but the pointer is `Copy`, `Eq` and `Hash`
  (`every_public_type_but_the_pointer_is_copy_eq_and_hash`), and the pointer is `Clone`, `Eq`,
  `Hash`, `Default`, `Display` and `FromStr` (`a_pointer_is_a_value_of_a_type_of_its_own`).
- **Every public type is `Send`, `Sync`, `UnwindSafe` and `RefUnwindSafe`**
  (`the_types_are_send_sync_unwind_safe_and_debug`), a refusal has no `source`
  (`a_refusal_is_one_error_with_no_source`), and a read gives the library's one error and does not
  wrap it (`a_read_gives_the_pointer_or_the_error_itself`).
- **The library has one dependency, ltr8-unicode-units**
  (`the_library_has_one_dependency_and_it_is_ltr8_unicode_units`), and needs no standard library but
  `alloc`, which the dependency needs too: CI builds for `thumbv7m-none-eabi`.
- **`is_valid`, `read_str`, every check and every refusal allocate nothing, `read` allocates
  once**, a `String` of the size of the pointer's text, which is its capacity, and none for the
  empty pointer; a write allocates only what its sink grows by, and a fold one buffer for tokens
  that hold an escape, in a fragment a `~` or a `%`, which grows at most once a token, and no text
  of the whole pointer
  (`tests/allocations.rs`, a counting allocator). The fold of a fragment is handed the tokens its
  read makes (`the_fold_of_a_fragment_is_handed_the_tokens_its_read_makes`).
- **An index and a count are exact** past a character of four octets and octets that are no UTF-8,
  an index in bytes from the start of the text given and a count in code points
  (`an_index_and_a_count_are_exact_past_wide_characters_and_ill_formed_octets`).
- **The UTF-8 of every character and of every leading octet is Table 3-7's**, for a pointer and
  for a fragment, `is_valid` and `read`, against `str::from_utf8`
  (`every_character_and_leading_octet_is_judged_as_the_host_does`).
- **A pointer is written as a `String` is, and pads to a width**
  (`a_pointer_pads_as_a_string_does`).
- **The suite's reader refuses what the contract says it must fail**: an option it does not know,
  an unknown member of a case, a README whose tables part from the adapter's listing, and a
  checkout at another commit than the pin, each a fault of the run and never a skip
  (`tests/reader/`).
- **No refusal's words hold three characters of `~`, `/` or `%` in a row taken from the input**,
  its message or its `Debug`, of texts read and written as given under four formats
  (`no_refusal_holds_three_characters_of_the_input_s_punctuation`).
