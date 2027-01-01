import a.BeforeIndentedCode;
import a.BehindBackslashInCode;
import a.BehindCodeOfHeading;
import a.BehindCodeOfItem;
import a.BehindCodeOfParagraph;
import a.BehindCodeOverBreak;
import a.BehindEmail;
import a.BehindEscapedBackslash;
import a.BehindEscapedBacktick;
import a.BehindOpenBacktick;
import a.BehindShorterRun;
import a.BehindTag;
import a.InClosingTag;
import a.InOpenComment;
import a.InTagNamePlace;
import a.InUnsoundCdata;
import a.InUnsoundInstruction;

class A {
  /// \\[BehindEscapedBackslash]
  int behindEscapedBackslash;

  /// \`[BehindEscapedBacktick]`
  int behindEscapedBacktick;

  /// `x [BehindOpenBacktick]
  int behindOpenBacktick;

  /// ``a ` b`` [BehindShorterRun]
  int behindShorterRun;

  /// `a\` [BehindBackslashInCode]`
  int behindBackslashInCode;

  /// a `
  ///
  /// [BehindCodeOfParagraph]
  int behindCodeOfParagraph;

  /// # a `
  /// [BehindCodeOfHeading] `
  int behindCodeOfHeading;

  /// - a `
  /// - [BehindCodeOfItem] `
  int behindCodeOfItem;

  /// a `
  /// ***
  /// [BehindCodeOverBreak] `
  int behindCodeOverBreak;

  /// \\[BeforeIndentedCode]
  ///
  ///     [BeforeIndentedCode]
  int beforeIndentedCode;

  /// x <a [InTagNamePlace]>
  int inTagNamePlace;

  /// x </a [InClosingTag]>
  int inClosingTag;

  /// x <!-- [InOpenComment]
  int inOpenComment;

  /// x <a@b> [BehindEmail]
  int behindEmail;

  /// x <a b=c d> [BehindTag]
  int behindTag;

  /// x <?? [InUnsoundInstruction] ?>
  int inUnsoundInstruction;

  /// x <![CDATA [InUnsoundCdata]]>
  int inUnsoundCdata;
}
