/** The module. */
@Deprecated(since = "9")
@SuppressWarnings("x")
open module a.b.c {
  requires static transitive x.y;
  requires z;

  exports p to
      q,
      r.s;

  opens t to
      u;

  provides a.S with
      a.I,
      b.J;

  uses c.D;
  uses e.F;

  requires w;
}
