import a.InAttribute;
import a.InAutolink;
import a.InBareAttribute;
import a.InCdata;
import a.InCode;
import a.InCodeOverLines;
import a.InDeclaration;
import a.InHtmlComment;
import a.InInstruction;
import a.InLongerCode;
import a.InQuotedAttribute;

class A {
  /// `[InCode]`
  int inCode;

  /// ``a ` [InLongerCode]``
  int inLongerCode;

  /// `a
  /// [InCodeOverLines]`
  int inCodeOverLines;

  /// <http://x[InAutolink]>
  int inAutolink;

  /// x <a href="[InAttribute]">
  int inAttribute;

  /// x <a b='[InQuotedAttribute]'/>
  int inQuotedAttribute;

  /// x <a b=[InBareAttribute]>
  int inBareAttribute;

  /// x <!-- [InHtmlComment] -->
  int inHtmlComment;

  /// x <? [InInstruction] ?>
  int inInstruction;

  /// x <!X [InDeclaration]>
  int inDeclaration;

  /// x <![CDATA[[InCdata]]]>
  int inCdata;
}
