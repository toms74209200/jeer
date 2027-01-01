import a.InAnchor;
import a.InCdata;
import a.InCode;
import a.InCodeAfterBreak;
import a.InCodeAfterHeading;
import a.InCodeAfterSee;
import a.InCodeAfterUnderline;
import a.InCodeByTab;
import a.InDiv;
import a.InFence;
import a.InFenceInfo;
import a.InHtmlComment;
import a.InHtmlDeclaration;
import a.InInstruction;
import a.InOpenFence;
import a.InPre;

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
