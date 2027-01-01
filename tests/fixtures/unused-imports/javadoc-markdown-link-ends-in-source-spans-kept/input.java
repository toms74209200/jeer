import a.B;
import a.C;
import a.D;
import a.E;
import a.F;
import a.G;
import a.H;
import a.I;
import a.J;
import a.K;
import a.L;
import a.M;

class A {
  /// [](B)
  int a1;

  /// ![][C]
  int a2;

  /// [ ][D]
  int a3;

  /// [E#f(F,
  /// G)]
  int a4;

  /// [x\
  /// ][H]
  int a5;

  /// [\
  /// x][I]
  int a6;

  /// [x
  /// y][J]
  int a7;

  /// [`x
  /// `][K]
  int a8;

  /// ![x
  /// ][L]
  int a9;

  /// [x
  /// ][M]
  ///
  /// [M]: y
  int a10;

  /// [N]: x
  /// "y"
  int a11;

  /// [N]: x
  /// "y
  ///
  /// z
  int a12;

  /// [N]: x
  /// "y
  /// ===
  int a13;

  /// > [N]: x
  /// > "y
  int a14;

  /// - [N]: x
  ///   "y
  int a15;

  /// [N]: x "y
  int a16;
}
