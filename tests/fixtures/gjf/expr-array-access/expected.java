class A {
  void f() {
    x = a[i];
    x = a[i][j + 1];
    x = this[0];
    x = B[0];
    x = (a)[0];
    x = "s"[0];
    x = new int[] {1}[0];
    x = a[0][1]::m;
    x = a[i++][b ? c : d];
    x =
        someVeryLongArrayName[someVeryLongIndexExpression + anotherLongIndexExpression][
            yetAnotherIndex];
    x =
        (someLongParenthesizedOperand + anotherOperand)
            [someVeryLongIndexExpressionName + anotherOne];
  }
}
