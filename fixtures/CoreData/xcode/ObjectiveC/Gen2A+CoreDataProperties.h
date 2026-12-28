//
//  Gen2A+CoreDataProperties.h
//
//
//  This file was automatically generated and should not be edited.
//

#import "Gen2A+CoreDataClass.h"


NS_ASSUME_NONNULL_BEGIN

@interface Gen2A (CoreDataProperties)

+ (NSFetchRequest<Gen2A *> *)fetchRequest NS_SWIFT_NAME(fetchRequest());

@property (nullable, nonatomic, copy) NSUUID *id;
@property (nullable, nonatomic, copy) NSNumber *opt;
@property (nullable, nonatomic, copy) NSNumber *reqI;
@property (nullable, nonatomic, copy) NSDate *reqD;
@property (nullable, nonatomic, copy) NSNumber *b;
@property (nullable, nonatomic, copy) NSNumber *dbl;
@property (nullable, nonatomic, copy) NSNumber *fl;
@property (nullable, nonatomic, copy) NSNumber *i32;
@property (nullable, nonatomic, copy) NSString *Cap;
@property (nullable, nonatomic, retain) NSData *data;
@property (nullable, nonatomic, retain) Foo *tt;
@property (nullable, nonatomic, copy) NSString *u_x;
@property (nullable, nonatomic, retain) NSSet<Gen2B *> *kids;
@property (nullable, nonatomic, retain) NSManagedObject *nc;
@property (nullable, nonatomic, retain) NSSet<NSManagedObject *> *ncs;

@end

@interface Gen2A (CoreDataGeneratedAccessors)

- (void)addKidsObject:(Gen2B *)value;
- (void)removeKidsObject:(Gen2B *)value;
- (void)addKids:(NSSet<Gen2B *> *)values;
- (void)removeKids:(NSSet<Gen2B *> *)values;

- (void)addNcsObject:(NSManagedObject *)value;
- (void)removeNcsObject:(NSManagedObject *)value;
- (void)addNcs:(NSSet<NSManagedObject *> *)values;
- (void)removeNcs:(NSSet<NSManagedObject *> *)values;

@end

NS_ASSUME_NONNULL_END
