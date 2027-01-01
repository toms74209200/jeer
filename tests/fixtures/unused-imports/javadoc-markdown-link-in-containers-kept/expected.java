import a.AfterSeeIndent;
import a.AfterSeeReference;
import a.InIndentedItem;
import a.InItem;
import a.InItemByTab;
import a.InLazyItem;
import a.InLazyQuote;
import a.InNestedItem;
import a.InQuote;

class A {
  /// - [InItem#f(int,
  ///   int)]
  int inItem;

  /// -	[InItemByTab#f(int,
  /// 	int)]
  int inItemByTab;

  /// - [InLazyItem#f(int,
  /// int)]
  int inLazyItem;

  /// > [InQuote#f(int,
  /// > int)]
  int inQuote;

  /// > [InLazyQuote#f(int,
  /// int)]
  int inLazyQuote;

  /// @see #f # [AfterSeeReference#g(int,
  /// int)]
  int afterSeeReference;

  /// @see #f
  ///     [AfterSeeIndent]
  int afterSeeIndent;

  /// - a
  ///
  ///     [InIndentedItem]
  int inIndentedItem;

  /// > - 1. a
  /// >
  /// >      [InNestedItem]
  int inNestedItem;
}
