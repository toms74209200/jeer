import a.B;
import a.C;
import a.D;
import a.E;
import a.F;
import a.G;

module m {
  requires B.x;

  exports C.y to
      D.z;

  uses E;

  provides F with
      G;
}
