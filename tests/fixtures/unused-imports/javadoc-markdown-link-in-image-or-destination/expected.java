
class A {
  /// [BeforeDestination](x)
  int beforeDestination;

  /// [BeforeTitle](x "y")
  int beforeTitle;

  /// [BeforeSingleQuotedTitle](x
  /// 'y')
  int beforeSingleQuotedTitle;

  /// [BeforePointedDestination](<x y>)
  int beforePointedDestination;

  /// [BeforeNestedParentheses](x(y))
  int beforeNestedParentheses;

  /// ![OfImage]
  int ofImage;

  /// ![x][OfImageLabel]
  int ofImageLabel;

  /// ![][OfImageWithoutText]
  int ofImageWithoutText;

  /// ![OfImageWithEmptyLabel][]
  int ofImageWithEmptyLabel;

  /// [x]([InDestination])
  int inDestination;

  /// [x](y "[InTitle]")
  int inTitle;

  /// [[x](y) ![[z](u)]](v) ![InLinkText]
  int inLinkText;

  /// [BeforeLabel][int]
  int beforeLabel;
}
