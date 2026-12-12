@interface A {
  Class<?> c() default java.lang.Object.class;

  int i() default Integer.MAX_VALUE;

  String s() default
      Constants.PREFIX + Constants.NAME + Constants.SUFFIX + Constants.OTHER_SUFFIX_VALUE;

  B b() default @B(Constants.VALUE);

  String[] t() default {
    Constants.FIRST_LONG_VALUE_NAME, Constants.SECOND_LONG_VALUE_NAME, Constants.THIRD
  };

  Class<?> d() default
      com.example.someverylongpackagename.anotherpackage.SomeVeryLongClassName.class;
}
