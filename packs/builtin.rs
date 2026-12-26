// The packs compiled into both hosts (docs/lessons.md): the seven topics, then the lessons.
// `include!`d as one expression by crates/web/src/lib.rs and desktop/src/store.rs, so a new
// lesson is one line here. Paths are relative to this file.
&[
    include_str!("sine.json"),
    include_str!("parabola.json"),
    include_str!("slope.json"),
    include_str!("harmonic.json"),
    include_str!("ohm.json"),
    include_str!("binary-search.json"),
    include_str!("powers-of-two.json"),
    // functions
    include_str!("lessons/functions.json"),
    // derivative
    include_str!("lessons/derivative.json"),
    // chain-rule
    include_str!("lessons/chain-rule.json"),
    // integral
    include_str!("lessons/integral.json"),
    // vectors
    include_str!("lessons/vectors.json"),
    // matrices
    include_str!("lessons/matrices.json"),
    // eigenvectors
    include_str!("lessons/eigenvectors.json"),
    // exponential
    include_str!("lessons/exponential.json"),
    // probability
    include_str!("lessons/probability.json"),
    // bayes
    include_str!("lessons/bayes.json"),
    // linear-regression
    include_str!("lessons/linear-regression.json"),
    // loss
    include_str!("lessons/loss.json"),
    // gradient-descent
    include_str!("lessons/gradient-descent.json"),
    // neuron
    include_str!("lessons/neuron.json"),
    // backpropagation
    include_str!("lessons/backpropagation.json"),
    // overfitting
    include_str!("lessons/overfitting.json"),
    // softmax
    include_str!("lessons/softmax.json"),
    // embeddings
    include_str!("lessons/embeddings.json"),
    // attention
    include_str!("lessons/attention.json"),
    // transformer
    include_str!("lessons/transformer.json"),
    // complexity
    include_str!("lessons/complexity.json"),
    // recursion
    include_str!("lessons/recursion.json"),
    // hash-table
    include_str!("lessons/hash-table.json"),
    // graphs
    include_str!("lessons/graphs.json"),
]
