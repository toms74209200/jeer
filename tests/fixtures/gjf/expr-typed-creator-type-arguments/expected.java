class T {
  void m() {
    x = new <@A T, U[]>B();
    y = new <List<String>, int>B(c) {};
    z = f().new <T>B();
    w = a.b.new <T, U>B().c();
    v =
        new <VeryLongTypeArgumentNumberOne, VeryLongTypeArgumentNumberTwo,
            VeryLongTypeArgumentNumberThree>Creation(argument);
  }
}
