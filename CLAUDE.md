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
./scripts/test-planted.sh   # the suite's reader fails on wrong answers planted in a copy
```

CI runs the job on Rust 1.85, the oldest `Cargo.toml` admits, and on the newest released. The
toolchains come from the `rustup` on the runner, and no action but the checkout is used. A
toolchain is named on the command line to run another than the default: `cargo +1.85 test`. The
test of `tests/limits.rs` that refuses a text of 1 GiB makes it of zero bytes, which no read
touches.

The suite is pinned by its commit in `scripts/fetch-references.sh`, and moving it is a change like
any other. **A suite that is not fetched fails the tests**, and is never skipped.
`LTR8_HUB_JSONPOINTER` names another checkout of the hub, so that the port is tested on a change to
the suite before the pin moves. `scripts/test-planted.sh` copies the suite with wrong answers in it
four times, and fails unless the reader fails and names each one: the hub's seven
(`conformance/tools/ltr8cases.py plant --kind answer`), one wrong answer of each kind the reader
compares (`scripts/plant-answers.py answers`), the hub's faults of version 3's parts
(`plant --kind write`), and faults of the suite as a whole (`scripts/plant-answers.py layout`). A
planting that falls on a case the port skips is named by the README's table of capabilities, which
then counts otherwise than the cases mark. The reader's own tests are in `tests/hub/main.rs`: each
comparison it makes fails a wrong answer put in place of the port's.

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

- **Every case of the hub's suite, of version 3 of the case format, runs and passes, but the 136 of
  `lone_surrogates`**, which the port declares it lacks, with the 30 of the writer's reason
  `LONE_SURROGATE` among them, which it declares too: no `str` of Rust's holds a lone surrogate, so
  a token to write that has one cannot be made. It declares none of `write_options`,
  `write_reasons` and `count`: a write takes both options, and its refusal carries its reason or
  constraint and a length's count. The 522 of `octets` run too, since a read takes bytes that are
  no UTF-8 (`tests/hub`). The counts are asserted by family, by format and in all, and so are the
  README's table of capabilities, its writer's reasons and its limits, of which it lists none, so a
  change of the pin changes them. The 4 cases that state an option below 0 run as refusals of the
  options, since a `u64` cannot hold one, and the 2 spellings out of bounds are each refused for
  the `min_length` their `written` breaks (`the_port_answers_every_case`). Each case's answers are
  gathered first and then compared (`observe`, `compare`): every read of its format, held to agree;
  of an accepted case, every write of the pointer read, by value and by tokens into a `String` and
  a `Vec<u8>`, with its checks, `written` read again, and the pointer made of its tokens with its
  parent and its child; of a `value`, every write of the format of its options, each writing
  `written` and reading it back, or refusing as the case says, its kind, constraint, count and
  bound compared, with nothing appended; and of a text, its write as given, or its refusal with the
  read's. Each comparison and each check fails a wrong answer put in place of the port's
  (`each_comparison_of_a_read_fails_a_wrong_answer_in_place_of_the_ports`,
  `each_comparison_of_a_write_fails_a_wrong_answer_in_place_of_the_ports`,
  `each_read_that_disagrees_fails_the_case`,
  `each_question_of_a_pointer_read_fails_a_wrong_answer_in_place_of_the_ports`,
  `each_question_of_a_value_and_of_a_text_as_given_fails_a_wrong_answer`), and every question is
  asked (`every_question_is_asked_of_a_case`). A case of an option that the reader does not know
  fails (`a_case_of_an_option_not_known_fails`), a wrong answer in a case is found
  (`a_wrong_answer_fails`, `scripts/test-planted.sh`), a stated index past the end of its text is a
  fault of the suite and not a clamp (`an_index_past_the_end_of_its_text_is_a_fault`), and so is a
  count or an index out of its place (`a_count_or_an_index_out_of_its_place_is_a_fault`), a suite
  not fetched fails (`a_suite_that_is_not_fetched_fails`), and one of another version is refused by
  name (`a_suite_of_another_version_is_refused_by_name`).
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
  `is_valid` read the same texts and refuse each with the same error (`ask` in `tests/hub`, of every
  case; `every_read_of_a_text_octets_and_a_slice_answers_alike`). `read_str` answers the caller's
  own text, borrowed (`the_text_as_given_is_the_callers_own`), and the fold is called once a token,
  in order, never for a text refused (`the_fold_is_handed_each_token_once_in_order`).
- **The write rule**: what a format reads it writes, to a text that reads back to an equal
  pointer, but where a bound on the length judges the spelling; a write is held to the bounds by
  what it would append, and a refused write appends nothing
  (`what_a_format_reads_it_writes_but_where_a_length_judges_the_spelling`,
  `a_write_is_held_to_the_bounds_and_a_refused_one_writes_nothing`, and each accepted case of the
  suite in `tests/hub`). `write_str` writes the text as given where `read_str` reads it
  (`the_text_as_given_is_written_where_it_is_read`).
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
  (`every_public_type_but_the_pointer_is_copy_eq_and_hash`), and the pointer is `Clone`, `Eq`, `Hash`, `Default`, `Display` and `FromStr`
  (`a_pointer_is_a_value_of_a_type_of_its_own`).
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
  that hold an escape (`tests/allocations.rs`, a counting allocator).
- **The UTF-8 of every character and of every leading octet is Table 3-7's**, for a pointer and
  for a fragment, `is_valid` and `read`, against `str::from_utf8`
  (`every_character_and_leading_octet_is_judged_as_the_host_does`).
- **A pointer is written as a `String` is, and pads to a width**
  (`a_pointer_pads_as_a_string_does`).
- **The suite's reader refuses what the contract says it must fail**: a case of a token with
  options, an unknown member of an answer, and a limit in the README's list, which the port has no
  refusal for (`a_case_of_a_token_with_options_fails`, `an_unknown_member_of_an_answer_fails`,
  `the_limits_are_read_from_their_table_alone`).
