IncludeLib("ITEM");
--huihuangzhiguo_level
MX_LANTERN_COUNT = 2;
GOLDFRUIT_MX_COUNT = 365;
TASKIDDAY = 2321;
TASKMAXEAT = 2314;
TASKEATCOUNT = 2322;
GOLDENSEED100_MAXCOUNT = 100;

function main(ItemIndex)
	if (GetLevel() < 120) then
		Say("<#> Độ rèn luyện của ngươi chưa đủ để ăn quả này.", 0)
		return 1
	end
	local nDate = tonumber(GetLocalDate("%m%d"))
	if ( GetTask(TASKIDDAY) ~= nDate ) then
		SetTask(TASKIDDAY, nDate)
		SetTask(TASKEATCOUNT, 0);
	end
	
	if ( GetTask(TASKIDDAY) == nDate and MX_LANTERN_COUNT <= GetTask(TASKEATCOUNT)) then
		local szMsg = format("<#>Hôm nay bạn đã ăn %d quả Hoàng Kim, võ công thăng tiến quá nhanh dễ gây tác dụng phản nghịch, ngày mai hãy tiếp tục vậy.",MX_LANTERN_COUNT)
		Say(szMsg, 0)
		Msg2Player(szMsg)
		return 1
	end
	
	local n_param = tonumber(GetItemParam(ItemIndex,1)) + 1
	local itemname = "<color=yellow>"..GetItemName(ItemIndex).."<color>"
	SetSpecItemParam(ItemIndex,1,n_param)
	SyncItem(ItemIndex)
	if (n_param >= GOLDENSEED100_MAXCOUNT) then
		RemoveItemByIndex(ItemIndex)
		Msg2Player("<#> "..itemname.."<#> đã sử dụng"..GOLDENSEED100_MAXCOUNT.."<#> lần, không thể dùng được nữa!")
	else
		Msg2Player("<#> "..itemname.."<#> còn có thể sử dụng"..(GOLDENSEED100_MAXCOUNT - n_param).."<#> lần")
	end
	
	SetTask(TASKMAXEAT, GetTask(TASKMAXEAT) + 1)	--如何保证从1开始计数呢？？
	SetTask(TASKEATCOUNT, GetTask(TASKEATCOUNT) + 1)
	local award_exp = 50000000
	AddOwnExp(award_exp)
	return 1
end


function GetDesc(nItem)	
	local szDesc = ""
	local n_param = tonumber(GetItemParam( nItem, 1 ))
	szDesc = szDesc..format("\nCó thể sử dụng<color=yellow>%d<color>lần", (GOLDENSEED100_MAXCOUNT - n_param));
	return szDesc;
end