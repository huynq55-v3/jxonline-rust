-- 送信任务.lua (送信任务主文件)
-- By: Dan_Deng(2003-12-08)

-- 各个级别的同伴剧情任务实体处理文件
Include ("\\script\\task\\partner\\master\\partner_master_main.lua");

Include("\\script\\task\\tollgate\\killbosshead.lua")
Include("\\script\\task\\tollgate\\messenger\\posthouse.lua")


Define_City = {"<#> Lâm An","<#> Phượng Tường","<#> Thành Đô","<#> Đại Lý ","<#> Biện Kinh","<#> Tương Dương","<#> Dương Châu"}

function default_talk(letter_laststation)

local nParTaskState = GetMasterTaskState(PARID_TASK_MASTER_002);
local aryTalk = {"<dec><npc>Đã lâu ta không màng đến chuyện trên giang hồ, thời cuộc lúc này quá hỗn loạn, ắt hẳn triều đình sẽ có nhiều việc phải làm."};

	if nParTaskState==nil then nParTaskState = 0; end;

	tinsert(aryTalk, "Ta muốn vì triều đình góp chút sức lực./especiallymessenger");
	tinsert(aryTalk, "Ta chỉ là tiện đường ghé qua!/no");
	
	CreateTaskSay(aryTalk);

end

function lastdefault_talk(letter_station)
	Uworld12 = GetTask(12)
	if (Uworld12 == 0) then				-- 随时可以开始任务（以前未做过）
		W12_get(letter_station)
	elseif (Uworld12 < 256) then		-- 任务中
		check_letter(letter_station)
	elseif (GetGameTime() >= Uworld12) then		-- 已超过重复时间限制，允许再次进行任务（暂时使用在线时间）
		W12_get(letter_station)
	else													-- 等待重复进行任务中
		Talk(1,"","Hiện thời chưa có công văn nào nhờ ngươi giúp! Hãy quay lại sau nhé! ")
	end
end

function W12_get(start_city)
	dest_city = random(1,7)				-- 现在是7个城市
	if (dest_city == start_city) then		-- 不允许送信的源城市与目标城市重复
		Talk(1,"","Hiện thời chưa có công văn nào nhờ ngươi giúp! Hãy quay lại sau nhé! ")
	else
		SetTaskTemp(3,start_city*10+dest_city)		-- 十位数为起始地，个位数为目标地
		Say("Ngày nay chiến sự tầng tầng, công văn nhiều, người đưa thư trong không đủ, ngươi muốn giúp đưa thư không? Mỗi lần đều có thù lao! ",2,"Đồng ý!/W12_get_yes","Không bằng lòng/no")
	end
end

function check_letter(get_city)
	x = GetTask(12)
	dest_city = mod(x,10)
	start_city = (x - dest_city) / 10		-- 应该肯定能整除
	if (dest_city == get_city) then			-- 目标城市
		if (HaveItem(231+x) == 1) then			-- 有信函能对应上，任务完成
			Talk(1,"","<#> Nhận được"..Define_City[start_city].."<#> làm tốt lắm! Đây là 500 lượng hậu tạ!")
			DelItem(231+x)
			SetTask(12,GetGameTime()+7200)				-- 两小时（7200秒）后可重复做任务
			i = random(1,10)		-- 随机给声望奖励
			AddRepute(i)
			Msg2Player("<#> Chuyển hàm thư thành công đến Dịch trạm mục tiêu, nhiệm vụ hoàn thành. Danh vọng của bạn tăng thêm "..i.."<#> điểm.")
			AddNote("Chuyển hàm thư thành công đến Dịch trạm mục tiêu, nhiệm vụ hoàn thành.")
			Earn(500)
		else												-- 信函丢失，取消任务
			Say("Công văn quan trọng mà lại làm mất? Lần này phiền lắm đây!  Đưa ta 2000 lượng ta sẽ giấu chuyện này đi",2,"Nộp tiền/W12_cancel","Ta đi kiếm thêm tiền/no")
		end
	elseif (start_city == get_city) then	-- 起始城市
		if (HaveItem(231+x) == 0) then			-- 信函丢失，取消任务
			Say("Công văn quan trọng mà lại làm mất? Lần này phiền lắm đây!  Đưa ta 2000 lượng ta sẽ giấu chuyện này đi",2,"Nộp tiền/W12_cancel","Ta đi kiếm thêm tiền/no")
		else
			Talk(1,"","Đây là công văn rất gấp!  Phiền ngươi đưa nhanh một tí! ")
		end
	else 																					-- 其它情况（任务未完成）
		Talk(1,"","<#> Hàm thư này không phải chuyển đến đây! Ngươi phải chuyển đến "..Define_City[dest_city].."<#> ")
	end
end

function W12_cancel()
	if (GetCash() >= 2000) then
		Pay(2000)
		SetTask(12,0)
		Msg2Player("Nhiệm vụ chuyển thư của bạn đã bị hủy.")
		AddNote("Nhiệm vụ chuyển thư của bạn đã bị hủy.")
		Talk(1,"","Lần này ta bỏ qua!  Sau này cần phải cẩn thận! ")
	else
		Talk(1,"","2000 lượng cũng không có!  Ngươi nghèo vậy sao? Có tiền rồi hãy đến tìm ta! ")
	end
end

function W12_get_yes()
	x = GetTaskTemp(3)
	dest_city = mod(x,10)
	start_city = (x - dest_city) / 10		-- 应该肯定能整除
	Talk(1,"","<#> Hãy giúp ta chuyển bức hàm thư này đến"..Define_City[dest_city].."<#>!")
	Msg2Player(Define_City[start_city].."<#> Hãy giúp ta chuyển bức hàm thư này đến"..Define_City[dest_city].."<#> ")
	AddNote("<#> Nhiệm vụ chuyển thư đến"..Define_City[start_city].."<#> "..Define_City[dest_city]..".")
	SetTask(12,x)
	AddEventItem(231+x)		-- 信函从242开始，城市从1开始
end

function no()
end
