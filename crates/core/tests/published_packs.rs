//! A built-in lesson never changes at a revision that was published: the store of a learner who
//! has it would refuse to open (`register_builtin_packs`).

use atlas_core::pack::Pack;

const BUILTIN: &[&str] = include!("../../../packs/builtin.rs");

/// Identifier, revision and digest of every built-in pack that reached a learner. Lines are only
/// added: with a release, one for every pack whose `rev` was raised since the last one.
const PUBLISHED: &[(&str, u32, &str)] = &[
    (
        "atlas.attention",
        1,
        "4f5f07492c655794711d7ca8e2f15a693a3fd3e9a478b456bc1919ba32bc18df",
    ),
    (
        "atlas.backpropagation",
        1,
        "d3848df65f9c069799e069fba709306874122aea0bc9d641bbf5f42b90733119",
    ),
    (
        "atlas.bayes",
        1,
        "49a1f50000a240775a418e674930e645a2b4fde78d4bd4b27a8fa242110ea3a9",
    ),
    (
        "atlas.binary-search",
        1,
        "fe64841840fb067dfc91f8a1d6216ea4932b9f4c50c9197e70fab82d2350e255",
    ),
    (
        "atlas.chain-rule",
        1,
        "dce561829a111226b61708e8e1d7842bcd8d8efb98b7c93bd4379851deb971fd",
    ),
    (
        "atlas.complexity",
        1,
        "a164fe899860918c6e4af91c402ffab0abc5e4491fd4da9a583d100addc14371",
    ),
    (
        "atlas.derivative",
        1,
        "f5c72a1a86e3f6723c1377ced63280e4928ec8c7e35ea3ffa9b14692478873f5",
    ),
    (
        "atlas.eigenvectors",
        1,
        "cdd54135e9f0e846fd6855e4496de0039815b6be2ebeb6a98530372c3d92dba0",
    ),
    (
        "atlas.embeddings",
        1,
        "0111009b76c855a0cbb269655b015e30f26540236f87d37c27435bc057b3075c",
    ),
    (
        "atlas.exponential",
        1,
        "ffc5e58899e78ca6a0724e44ad9cbf2303bd01cdae48f034a363eccc63909656",
    ),
    (
        "atlas.functions",
        1,
        "1c0c92aafc26b650679091c72063b43df74dd65c716231004431ed88738bfa72",
    ),
    (
        "atlas.gradient-descent",
        1,
        "20837e68b86898463960869fc42507b9cadcb2a26b85dd1a0a6e982a17b82f96",
    ),
    (
        "atlas.graphs",
        1,
        "9df1e7b83e6ea643bd11a82cc14d0f09d84768360db9ada36fa2f3a18bdd49c5",
    ),
    (
        "atlas.harmonic",
        1,
        "f8ac5956fa05696e3ac28240c48dc30b3b0315974c9541794f99f5dfb2decc62",
    ),
    (
        "atlas.hash-table",
        1,
        "b8f4631faa0b8192c1b7f5aafd9267653537e5c3b26080f2843f37a43f112fb5",
    ),
    (
        "atlas.integral",
        1,
        "e2800bbb6f342034505accb0fdac68950cc5f4d12c0bdf822df28aa6f6a8ed92",
    ),
    (
        "atlas.linear-regression",
        1,
        "6db614f5ddf5295fd9d843d4fba009c026516bf9922973cd9ad270aab370f023",
    ),
    (
        "atlas.loss",
        1,
        "59f90e06fff46047e35c2665faa0f687504324c43514b021eef52ffc17fbe15d",
    ),
    (
        "atlas.matrices",
        1,
        "3399960e5fd4196b9534e9e7f747bc468a8ef64c89298c296a4efb94e362bf18",
    ),
    (
        "atlas.neuron",
        1,
        "9f57496b9ab79de8539795e784d4c277e0ef6e5d7a716e2e70800da5036837d3",
    ),
    (
        "atlas.ohm",
        1,
        "affc204ba097e15d3d462888ac6ea3abd8b2c1d505daf63a6fd95b66e9523ec1",
    ),
    (
        "atlas.overfitting",
        1,
        "7f643ce7d5073e859c48c05898f114ccecf9cb0968cfe1d6dea3943dd75e7e21",
    ),
    (
        "atlas.parabola",
        1,
        "b37b81ac0bd98bae636c36aa915f7869182ac2ed4dbd0d5e598c28495671f6ee",
    ),
    (
        "atlas.powers-of-two",
        1,
        "39b1909b338cb7c1c8f257c74c5449ebc5b9f3e26628e568c122c73d0b7b3580",
    ),
    (
        "atlas.probability",
        1,
        "b9bd32cac98cc78cd508f2a77f60d117f248108153421214c9eee57a3ebebdb2",
    ),
    (
        "atlas.recursion",
        1,
        "f6e6bbb78f8ad21584872df9035c7e0dda7d0632c9c8acead6367f7b12d12ae6",
    ),
    (
        "atlas.sine",
        1,
        "848f978df05b8dcbf178e2b5c0cb0e18b792dbf4618c9dde66550361ec3e34e3",
    ),
    (
        "atlas.slope",
        1,
        "794703e89fe351729a5b9f6f41fc1460eeff2838f494538123a43a8cd1d51369",
    ),
    (
        "atlas.softmax",
        1,
        "d6ddd33d55bcd8f8e2c3610b127a9b50bd5cc4be126fde1420fb9fdb93b0cdb2",
    ),
    (
        "atlas.solids",
        1,
        "fb643d1c2385ae8cf05c2885443f0ac70a25401e13c6214296b2253c4e151f6b",
    ),
    (
        "atlas.transformer",
        1,
        "e6b65985259025655ba994c53ce1be1a943b2a767f759ef0c28728d42f8c2486",
    ),
    (
        "atlas.vectors",
        1,
        "6cdd147bd50016a122824fae2c4959360d85904da08c682b191431bd2787ba80",
    ),
];

#[test]
fn a_published_pack_never_changes_at_its_revision() {
    assert_eq!(PUBLISHED.len(), 32);
    for text in BUILTIN {
        let p = Pack::parse(text).expect("a built-in pack");
        let (id, rev) = (p.id().as_str(), p.rev().0);
        let of_id = || PUBLISHED.iter().filter(|x| x.0 == id);
        match of_id().find(|x| x.1 == rev) {
            Some(x) => assert_eq!(p.digest(), x.2, "{id}@{rev} changed: raise its rev"),
            None => assert!(
                of_id().all(|x| x.1 < rev),
                "{id}@{rev} is older than published"
            ),
        }
    }
}
