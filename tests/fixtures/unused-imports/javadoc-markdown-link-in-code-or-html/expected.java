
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
