
class A {
  /// ~~~
  /// [InFence]
  /// ~~~
  /// a
  int inFence;

  /// ~~~
  /// a
  ///
  /// [InOpenFence]
  int inOpenFence;

  /// ~~~ [InFenceInfo]
  int inFenceInfo;

  /// a
  ///
  ///     [InCode]
  int inCode;

  /// a
  ///
  /// 	[InCodeByTab]
  int inCodeByTab;

  /// # a
  ///     [InCodeAfterHeading]
  int inCodeAfterHeading;

  /// a
  /// ===
  ///     [InCodeAfterUnderline]
  int inCodeAfterUnderline;

  /// * * *
  ///
  ///     [InCodeAfterBreak]
  int inCodeAfterBreak;

  /// @see #f
  ///
  ///     [InCodeAfterSee]
  int inCodeAfterSee;

  /// <div>
  /// [InDiv]
  /// </div>
  int inDiv;

  /// <a href="[InAnchor]">
  int inAnchor;

  /// <pre>
  ///
  /// [InPre]
  /// </pre>
  int inPre;

  /// <!--
  ///
  /// [InHtmlComment]
  /// -->
  int inHtmlComment;

  /// <?
  ///
  /// [InInstruction]
  /// ?>
  int inInstruction;

  /// <!A
  ///
  /// [InHtmlDeclaration]
  /// >
  int inHtmlDeclaration;

  /// <![CDATA[
  ///
  /// [InCdata]
  /// ]]>
  int inCdata;
}
