import a.B;
import a.C;
import a.D;

seal­ed class A permits E {
  int f(Object o) {
    rec­ord R(int x) {}
    return switch (o) {
      case R(int x) wh­en x > 1 -> {
        yie­ld 1;
      }
      case B b wh­en b.c() -> 2;
      default -> 3;
    };
  }
}

non­-seal­ed class E extends A {
  C c;
}
