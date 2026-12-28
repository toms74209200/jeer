import a.B;
import a.C;
import a.D;

s\u0065aled class A \u0070ermits E {
  int f(Object o) {
    recor\uu0064 R(int x) {}
    return switch (o) {
      case R(int x) wh\u00aden x > 1 -> {
        y\u0069eld 1;
      }
      case B b wh\u00aden b.c() -> 2;
      default -> 3;
    };
  }
}

n\u006fn-s\u0065aled class E extends A {
  C c;
}
