//
//  Alpha+CoreDataProperties.h
//
//
//  This file was automatically generated and should not be edited.
//

#import "Alpha+CoreDataClass.h"


NS_ASSUME_NONNULL_BEGIN

@interface Alpha (CoreDataProperties)

+ (NSFetchRequest<Alpha *> *)fetchRequest;

@property (nonatomic) int16_t tInteger16;
@property (nonatomic) int32_t tInteger32;
@property (nonatomic) int64_t tInteger64;
@property (nullable, nonatomic, copy) NSDecimalNumber *tDecimal;
@property (nonatomic) double tDouble;
@property (nonatomic) float tFloat;
@property (nullable, nonatomic, copy) NSString *tString;
@property (nonatomic) BOOL tBoolean;
@property (nullable, nonatomic, copy) NSDate *tDate;
@property (nullable, nonatomic, retain) NSData *tBinary;
@property (nullable, nonatomic, copy) NSUUID *tUUID;
@property (nullable, nonatomic, copy) NSURL *tURI;
@property (nullable, nonatomic, retain) NSObject *tTransformable;
@property (nonatomic) int16_t sInteger16;
@property (nonatomic) int32_t sInteger32;
@property (nonatomic) int64_t sInteger64;
@property (nullable, nonatomic, copy) NSDecimalNumber *sDecimal;
@property (nonatomic) double sDouble;
@property (nonatomic) float sFloat;
@property (nullable, nonatomic, copy) NSString *sString;
@property (nonatomic) BOOL sBoolean;
@property (nonatomic) NSTimeInterval sDate;
@property (nullable, nonatomic, retain) NSData *sBinary;
@property (nullable, nonatomic, copy) NSUUID *sUUID;
@property (nullable, nonatomic, copy) NSURL *sURI;
@property (nullable, nonatomic, retain) NSObject *sTransformable;
@property (nullable, nonatomic, copy) NSString *need;
@property (nullable, nonatomic, retain) [String] *tr2;
@property (nullable, nonatomic, retain) NSSet<GenB *> *many;
@property (nullable, nonatomic, retain) NSOrderedSet<GenB *> *ord;
@property (nullable, nonatomic, retain) GenB *one;

@end

@interface Alpha (CoreDataGeneratedAccessors)

- (void)addManyObject:(GenB *)value;
- (void)removeManyObject:(GenB *)value;
- (void)addMany:(NSSet<GenB *> *)values;
- (void)removeMany:(NSSet<GenB *> *)values;

- (void)insertObject:(GenB *)value inOrdAtIndex:(NSUInteger)idx;
- (void)removeObjectFromOrdAtIndex:(NSUInteger)idx;
- (void)insertOrd:(NSArray<GenB *> *)value atIndexes:(NSIndexSet *)indexes;
- (void)removeOrdAtIndexes:(NSIndexSet *)indexes;
- (void)replaceObjectInOrdAtIndex:(NSUInteger)idx withObject:(GenB *)value;
- (void)replaceOrdAtIndexes:(NSIndexSet *)indexes withOrd:(NSArray<GenB *> *)values;
- (void)addOrdObject:(GenB *)value;
- (void)removeOrdObject:(GenB *)value;
- (void)addOrd:(NSOrderedSet<GenB *> *)values;
- (void)removeOrd:(NSOrderedSet<GenB *> *)values;

@end

NS_ASSUME_NONNULL_END
