import a.AfterAnchor;
import a.AfterBreak;
import a.AfterCode;
import a.AfterDiv;
import a.AfterFence;
import a.AfterLazyIndent;
import a.AfterPre;
import a.InUnderlined;

class A {
  /// ~~~
  /// a
  /// ~~~
  /// [AfterFence]
  int afterFence;

  /// a
  ///
  ///     b
  /// [AfterCode]
  int afterCode;

  /// a
  ///     [AfterLazyIndent]
  int afterLazyIndent;

  /// <pre>
  /// ~~~
  /// </pre>
  /// [AfterPre]
  int afterPre;

  /// a
  /// <a>
  /// [AfterAnchor]
  int afterAnchor;

  /// <div>
  /// a
  ///
  /// [AfterDiv]
  int afterDiv;

  /// a
  /// [InUnderlined]
  /// ---
  int inUnderlined;

  /// ***
  /// [AfterBreak]
  int afterBreak;
}
