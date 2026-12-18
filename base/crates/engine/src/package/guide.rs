//! ctx extension guide: the built-in authoring guide, embedded in layers. The stance prints with
//! no topic; blocks, patterns, formats, example, names, and docs each print one layer. The guide
//! is agent facing, reads no workspace data, and is versioned with the binary.

use ctx_storage::sys::q;

use crate::stream::Output;
const STANCE: &[u8] = include_bytes!("guide/stance");

const TOPICS: &[(&[u8], &[u8], &[u8])] = &[
    (
        b"blocks",
        include_bytes!("guide/blocks"),
        b"the building blocks and what each one is for",
    ),
    (
        b"patterns",
        include_bytes!("guide/patterns"),
        b"three extensions that need no code",
    ),
    (
        b"formats",
        include_bytes!("guide/formats"),
        b"the manifest, module, help, data, container, law, and rhythm shapes",
    ),
    (
        b"example",
        include_bytes!("guide/example"),
        b"a Go bookmarks extension end to end",
    ),
    (
        b"names",
        include_bytes!("guide/names"),
        b"the installed name, the law fragment name, and the name edge",
    ),
    (
        b"docs",
        include_bytes!("guide/docs"),
        b"where the repository's depth lives",
    ),
];

pub const HELP: &[u8] = b"usage: ctx extension guide [<topic>]
prints the built-in authoring guide in layers: the stance with no topic, or blocks, patterns, formats, example, names, or docs
the guide is agent facing, reads no workspace data, and is versioned with ctx; the repository's docs carry the depth
exit codes: 0 the layer printed; 1 an unknown topic or an argument after the layer
";

const USAGE: &[u8] = b"ctx extension guide: usage: ctx extension guide [<topic>]";

fn out(b: &[u8], sink: &mut Output) -> i32 {
    super::answer(b, sink)
}

fn unknown(topic: &[u8], sink: &mut Output) -> i32 {
    let mut text = crate::unit_verbs::wire::cat(&[
        b"extension guide: unknown topic '",
        topic,
        b"' (blocks, patterns, formats, example, names, or docs)\n",
    ]);
    text.extend_from_slice(USAGE);
    text.push(b'\n');
    sink.err(&q(&[b"ctx: ", text.as_slice(), b"\n"]));
    1
}

pub fn run(args: &[Vec<u8>], sink: &mut Output) -> i32 {
    if args.is_empty() {
        let mut body = STANCE.to_vec();
        body.extend_from_slice(b"\ntopics:\n");
        for (name, _, what) in TOPICS {
            body.extend_from_slice(&crate::unit_verbs::wire::cat(&[
                b"  ", name, b"  ", what, b"\n",
            ]));
        }
        body.extend_from_slice(b"read one: ctx extension guide <topic>\n");
        return out(&body, sink);
    }
    if args.len() != 1 {
        sink.err(&q(&[b"ctx: ", USAGE, b"\n"]));
        sink.err(&q(&[b"ctx: ", &b"\n"[..], b"\n"]));
        return 1;
    }
    let topic = args[0].as_slice();
    for (name, body, _) in TOPICS {
        if *name == topic {
            return out(body, sink);
        }
    }
    unknown(topic, sink)
}
