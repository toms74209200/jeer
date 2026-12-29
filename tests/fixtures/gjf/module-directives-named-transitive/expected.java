module transitive {
  requires transitive b;
  requires static transitive c.transitive;
  requires transitive static d;
  requires transitive /* c */ e;
  requires transitiveb;

  exports transitive;

  opens transitive.a to
      transitive,
      b;

  uses transitive;

  provides transitive.B with
      transitive.C;
}
