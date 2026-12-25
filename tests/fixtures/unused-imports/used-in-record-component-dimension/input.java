import a.B;
import a.C;
import a.D;
import a.E;
import a.Unused;

record R(int a @B [], int b @C(D.X) [], int... c @E [] []) {}
